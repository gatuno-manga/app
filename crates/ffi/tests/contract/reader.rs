//! Two devices on one chapter (#943): one reads, the other opens it and lands there, by the
//! reader, its triggers and its run as the app wires them.

use std::sync::Arc;

use gatuno_content::{ChapterKind, Content, StoredCovers};
use gatuno_downloads::{Downloads, Reading, Wiring as DownloadsWiring};
use gatuno_progress::{AppSignals, HttpSync, Progress, Save, SyncServer, SyncSignals, Target};
use gatuno_reader::domain::State;
use gatuno_reader::{Reader, Wiring};
use gatuno_store::Migrations;
use gatuno_testkit::in_memory_store;
use tokio::runtime::Handle;

use crate::app::{App, BOOK, book, chapter, run, signed_in, until};

/// The chapter of three pages.
const CHAPTER: u32 = 1;

/// A device of the account: a progress store of its own.
fn a_device(app: &App) -> Arc<Progress> {
    let sets = [Content::set(), Progress::set()];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    Arc::new(Progress::build(database, Arc::clone(&app.session)))
}

async fn synced(app: &App, device: &Progress) {
    let server = HttpSync::new(Arc::clone(&app.http));
    let run = device.begin().sync(&server).await;
    run.expect("POST /users/me/reading-progress/sync");
}

/// The first device reads to the second page and sends it.
async fn reads(app: &App, device: &Progress) {
    synced(app, device).await;
    let target = Target {
        book: book(BOOK),
        chapter: chapter(CHAPTER),
        kind: ChapterKind::Image,
        total_pages: Some(3),
    };
    let save = Save {
        target,
        page: 1,
        furthest: 1,
    };
    device.save(&device.scope(), &save).expect("save");
    synced(app, device).await;
}

fn reader_of(app: &App, progress: &Arc<Progress>) -> Reader {
    let covers = StoredCovers::new(Arc::clone(&app.database), Arc::clone(&app.images));
    let downloads = Arc::new(Downloads::build(DownloadsWiring {
        database: Arc::clone(&app.database),
        content: Arc::clone(&app.content),
        covers: Arc::new(covers),
        directory: app.directory.path().join("downloads"),
        session: Arc::clone(&app.session),
    }));
    let reading = Reading::build(downloads, Arc::clone(&app.content));
    Reader::build(Wiring {
        content: Arc::clone(&app.content),
        reading: Arc::new(reading),
        images: Arc::clone(&app.images),
        documents: app.directory.path().join("documents"),
        progress: Arc::clone(progress),
        http: Arc::clone(&app.http),
        runtime: Handle::current(),
    })
}

fn at_the_second_page(state: &State) -> bool {
    matches!(state, State::Loaded(loaded) if loaded.start_page == 1)
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_chapter_opens_where_the_other_device_left_it() {
    run(async {
        let app = signed_in().await;
        let (one, other) = (a_device(app), a_device(app));
        reads(app, &one).await;
        let server: Arc<dyn SyncServer> = Arc::new(HttpSync::new(Arc::clone(&app.http)));
        let signals: Box<dyn SyncSignals> =
            Box::new(AppSignals::new(&app.session, &app.http, &app.device));
        let _syncing = other.start_sync(&Handle::current(), (server, signals));
        let screen = reader_of(app, &other).open(chapter(CHAPTER), None);
        let moved = until(screen.watch(), at_the_second_page).await;
        assert!(matches!(moved, State::Loaded(loaded) if loaded.pages.len() == 3));
        assert_eq!(screen.current_page(), 1);
        // Opening it wrote nothing over what the first device read.
        synced(app, &one).await;
        let user = one.scope();
        let row = one.progress(user.user(), &chapter(CHAPTER)).expect("store");
        assert_eq!(row.map(|row| row.page), Some(1));
        screen.close();
    });
}
