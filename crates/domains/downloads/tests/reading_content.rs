//! The reader over the real content cache: a chapter the engine downloaded opens with the
//! manifest `content` stored, and what the cover pin of a download keeps alive is what opening
//! needs. `Content::stored_manifest` is `None` once the book row is gone (a manifest of a book
//! that is not cached is not stored), and then a done chapter opens as damaged and is paused, so
//! it is fetched again; the pin of the owner `download` is what stops that for a healthy one.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gatuno_content::{ChapterContent, Content, Covers, Wiring};
use gatuno_downloads::{Damage, Downloaded, Opened, Reading, State};
use gatuno_http::Http;
use gatuno_images::{Directories, Images};
use gatuno_preferences::SensitiveContent;
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, recorded_with};
use serde_json::json;

use common::raw::{self, Raw};
use common::rig::{Before, Rig, Setup, images, mount, on_runtime, parts, rig, until};
use common::{AKIRA, Library, book, chapter};

struct World {
    api: HttpMock,
    rig: Rig,
    content: Arc<Content>,
    covers: Covers,
    database: Arc<Database>,
    _root: tempfile::TempDir,
}

fn database() -> Arc<Database> {
    let sets = [
        Images::set(),
        Content::set(),
        gatuno_downloads::Downloads::set(),
    ];
    let kept = tempfile::tempdir().expect("dir").keep();
    let database = Database::open(&kept.join("store"), &sets);
    Arc::new(database.expect("store"))
}

async fn mount_book(api: &HttpMock) {
    let body = recorded_with(
        "book",
        &json!({"id": AKIRA, "title": "Akira", "description": null,
        "cover": null, "coverMetadata": null, "type": "manga", "publication": 1988,
        "totalChapters": 1, "createdAt": "2024-05-06T07:08:09.000Z",
        "updatedAt": "2025-06-07T08:09:10.000Z", "authors": [], "tags": [],
        "sensitiveContent": []}),
    )
    .expect("recorded");
    let route = Mock::given(method("GET")).and(path(format!("/books/{AKIRA}")));
    let answer = ResponseTemplate::new(200).set_body_json(body);
    route.respond_with(answer).mount(api.server()).await;
}

/// The content object over the store, as the app builds it, with its client.
fn content_over(api: &HttpMock, database: &Arc<Database>) -> (Arc<Content>, Arc<Http>) {
    let (session, http) = parts(&api.uri());
    let settings = tempfile::tempdir().expect("dir").keep();
    let opened = gatuno_preferences::open(
        settings.join("settings.json"),
        Arc::new(FakeSecretStore::new()),
    );
    opened
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("value");
    let content = Content::build(Wiring {
        database: Arc::clone(database),
        session,
        http: Arc::clone(&http),
        settings: Arc::new(opened),
    });
    (Arc::new(content), http)
}

/// Chapter 1 downloaded by the engine over the store.
async fn download(api: &HttpMock, database: &Arc<Database>) -> Rig {
    let raw = Raw::start();
    raw.serve("/1-1.webp", vec![raw::whole(b"page-1")]);
    let pages = [(raw.url("/1-1.webp"), None)];
    mount(api, 1, &images(1, &book(AKIRA), &pages)).await;
    let mut setup = Setup::on(&api.uri());
    setup.before = Some(Before {
        database: Arc::clone(database),
        library: Library::new(2),
        directory: tempfile::tempdir().expect("directory"),
    });
    let rig = rig(setup);
    rig.queue(&[1]).await;
    let _engine = rig.start();
    until("the chapter is done", || rig.is(1, State::Done)).await;
    rig
}

/// The book cached by `content`, then chapter 1 downloaded by the engine over the same store.
async fn world() -> World {
    let api = HttpMock::start().await;
    mount_book(&api).await;
    let database = database();
    let (content, http) = content_over(&api, &database);
    content.book_details(&book(AKIRA)).await.expect("book");
    let root = tempfile::tempdir().expect("dir");
    let directories = Directories {
        covers: root.path().join("covers"),
        pages: root.path().join("pages"),
    };
    let images = Arc::new(Images::build(directories, Arc::clone(&database), http));
    let covers = Covers::build(Arc::clone(&database), images);
    let rig = download(&api, &database).await;
    World {
        api,
        rig,
        content,
        covers,
        database,
        _root: root,
    }
}

impl World {
    fn reading(&self) -> Reading {
        Reading::build(Arc::clone(&self.rig.downloads), Arc::clone(&self.content))
    }

    fn open(&self) -> Opened {
        self.reading().open(&chapter(1)).expect("open")
    }

    fn ready(&self) -> Box<Downloaded> {
        match self.open() {
            Opened::Ready(found) => found,
            other => panic!("the chapter did not open: {other:?}"),
        }
    }

    fn age_book(&self, days: u32) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let aged = now
            .saturating_sub(Duration::from_hours(24).saturating_mul(days))
            .as_secs();
        let connection = self.database.connection();
        let changed = connection.execute(
            "UPDATE content_books SET last_accessed_at = ?1 WHERE id = ?2",
            (i64::try_from(aged).unwrap_or(0), AKIRA),
        );
        drop(connection);
        assert_eq!(changed.expect("update"), 1);
    }
}

#[test]
fn a_chapter_the_engine_downloaded_opens_with_the_manifest_content_stored() {
    on_runtime(async {
        let world = world().await;
        let fetched = world
            .content
            .fetch_chapter_manifest(&chapter(1), Duration::from_secs(5))
            .await
            .expect("manifest");
        let ready = world.ready();
        assert_eq!(ready.manifest(), &fetched);
        assert_eq!(ready.files().len(), 1);
        let _ = &world.api;
    });
}

#[test]
fn the_pin_of_a_download_keeps_the_book_and_its_manifest_past_the_retention() {
    on_runtime(async {
        let world = world().await;
        world
            .covers
            .pin(&book(AKIRA), "download:guest")
            .expect("pin");
        world.age_book(100);
        let evicted = world.covers.evict_stale(SystemTime::now()).expect("evict");
        assert_eq!(evicted, 0);
        assert!(matches!(world.open(), Opened::Ready(_)));
        assert_eq!(world.rig.state(1), Some(State::Done));
    });
}

#[test]
fn without_the_pin_an_evicted_book_makes_the_chapter_damaged_and_paused() {
    on_runtime(async {
        let world = world().await;
        world.age_book(100);
        let evicted = world.covers.evict_stale(SystemTime::now()).expect("evict");
        assert_eq!(evicted, 1);
        assert_eq!(world.open(), Opened::Damaged(Damage::Manifest));
        assert_eq!(world.rig.state(1), Some(State::Paused));
    });
}

/// The server scrapes chapter 1 again and answers it with `pages`.
async fn scraped_again(world: &World, pages: &[(String, Option<u64>)]) {
    world.api.reset().await.expect("reset");
    let mut body = images(1, &book(AKIRA), pages);
    body["scrapingStatus"] = "process".into();
    mount(&world.api, 1, &body).await;
    let seen = world.content.chapter_manifest(&chapter(1)).await;
    seen.expect("the server's answer");
}

/// The address of the first page of an image chapter.
fn first_page(content: &ChapterContent) -> String {
    match content {
        ChapterContent::Images { pages } => pages[0].url.clone(),
        other => panic!("not images: {other:?}"),
    }
}

#[test]
fn a_downloaded_chapter_still_opens_while_the_server_scrapes_it_again() {
    on_runtime(async {
        let world = world().await;
        let before = world.ready();
        let content = &before.manifest().content;
        scraped_again(&world, &[(first_page(content), None)]).await;
        assert_eq!(world.ready().files(), before.files());
        scraped_again(&world, &[]).await;
        let after = world.ready();
        assert_eq!(first_page(&after.manifest().content), first_page(content));
        assert_eq!(world.rig.state(1), Some(State::Done));
    });
}

#[test]
fn a_downloaded_chapter_keeps_its_pages_after_the_server_replaced_them() {
    on_runtime(async {
        let world = world().await;
        // Never opened before the replacement: what it keeps is what it was downloaded with.
        let stored = world.content.stored_manifest(&chapter(1)).expect("store");
        let downloaded = stored.expect("a manifest").content;
        let url = first_page(&downloaded);
        let replaced = [
            (format!("{url}-new-1"), None),
            (format!("{url}-new-2"), None),
        ];
        scraped_again(&world, &replaced).await;
        let stored = world.content.stored_manifest(&chapter(1)).expect("store");
        let stored = stored.expect("a manifest").content;
        assert_eq!(first_page(&stored), replaced[0].0);
        let after = world.ready();
        assert_eq!(after.manifest().content, downloaded);
        assert_eq!(after.files().len(), 1);
        assert_eq!(world.rig.state(1), Some(State::Done));
    });
}
