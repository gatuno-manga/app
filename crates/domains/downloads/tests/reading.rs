//! A downloaded chapter as a reading source (`DOWN-C19`): chapters the engine really downloaded
//! are opened back, and every way a done chapter can be damaged is reported and paused.

#![cfg(test)]

pub mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_content::{Chapter, ChapterContent, ChapterKind, DocumentFormat, Manifest, PageImage};
use gatuno_content::{ServerRead, TextFormat};
use gatuno_core::ChapterId;
use gatuno_downloads::{
    Availability, ByteCount, Damage, Downloaded, DownloadedFile, Downloads, Event, Opened, Reading,
    State, StoreFailure, StoredManifests,
};
use gatuno_testkit::HttpMock;

use common::raw::{self, Raw};
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, until};
use common::{
    AKIRA, Fixture, Library, Pins, Server, Users, book, built_for, chapter, name, store, user,
    write_file,
};

/// The manifests `content` would have stored.
#[derive(Debug, Default)]
struct Shelf(Mutex<HashMap<ChapterId, Manifest>>);

impl Shelf {
    fn keep(&self, number: u32, content: ChapterContent) {
        let manifest = Manifest {
            chapter: Chapter {
                chapter_id: chapter(number),
                book_id: book(AKIRA),
                title: None,
                index: f64::from(number),
                language_code: "pt-BR".to_owned(),
                kind: ChapterKind::Image,
                status: None,
                neighbours: None,
                server_read: ServerRead::Unknown,
            },
            content,
        };
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.insert(chapter(number), manifest);
    }
}

impl StoredManifests for Shelf {
    fn get(&self, target: &ChapterId) -> Result<Option<Manifest>, StoreFailure> {
        let held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(held.get(target).cloned())
    }
}

fn pages(raw: &Raw, number: u32, count: u32) -> Vec<(String, Option<u64>)> {
    (1..=count)
        .map(|each| {
            let path = format!("/{number}-{each}.webp");
            raw.serve(&path, vec![raw::whole(format!("page-{each}").as_bytes())]);
            (raw.url(&path), None)
        })
        .collect()
}

fn page_images(urls: &[(String, Option<u64>)]) -> ChapterContent {
    let pages = urls.iter().enumerate().map(|(index, (url, _))| PageImage {
        index: u32::try_from(index).expect("index"),
        url: url.clone(),
        metadata: None,
    });
    ChapterContent::Images {
        pages: pages.collect(),
    }
}

/// Downloads chapter 1 of two pages with the engine and keeps its manifest.
async fn two_pages() -> (HttpMock, Rig, Reading) {
    let api = HttpMock::start().await;
    let raw = Raw::start();
    let urls = pages(&raw, 1, 2);
    mount(&api, 1, &images(1, &book(AKIRA), &urls)).await;
    let shelf = Arc::new(Shelf::default());
    shelf.keep(1, page_images(&urls));
    let (rig, reading) = downloaded(&api, shelf).await;
    // The raw server must outlive the transfer only.
    drop(raw);
    (api, rig, reading)
}

async fn downloaded(api: &HttpMock, shelf: Arc<Shelf>) -> (Rig, Reading) {
    let rig = rig(Setup::on(&api.uri()));
    rig.queue(&[1]).await;
    let _engine = rig.start();
    until("the chapter is done", || rig.is(1, State::Done)).await;
    let reading = Reading::new(Arc::clone(&rig.downloads), shelf);
    (rig, reading)
}

fn opened(reading: &Reading, number: u32) -> Opened {
    reading.open(&chapter(number)).expect("open")
}

fn ready(reading: &Reading) -> Box<Downloaded> {
    match opened(reading, 1) {
        Opened::Ready(found) => found,
        other => panic!("the chapter did not open: {other:?}"),
    }
}

#[test]
fn a_downloaded_chapter_opens_with_its_manifest_and_the_file_of_every_page() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        let ready = ready(&reading);
        assert_eq!(ready.files().len(), 2);
        let first = ready.page(0).expect("page");
        assert_eq!(first.name(), &name("pages/0001.webp"));
        assert_eq!(first.path(), rig.file(1, "pages/0001.webp"));
        assert_eq!(first.length(), ByteCount::new(6));
        assert_eq!(std::fs::read(first.path()).expect("bytes"), b"page-1");
        let second = ready.page(1).expect("page");
        assert_eq!(std::fs::read(second.path()).expect("bytes"), b"page-2");
        assert!(ready.page(2).is_none());
        assert!(matches!(
            ready.manifest().content,
            ChapterContent::Images { .. }
        ));
    });
}

#[test]
fn the_answers_are_the_same_with_the_server_unreachable() {
    on_runtime(async {
        let (api, rig, reading) = two_pages().await;
        rig.library.set_server(Server::Unreachable);
        drop(api);
        assert!(matches!(opened(&reading, 1), Opened::Ready(_)));
        let chapters = [chapter(1)];
        assert_eq!(
            reading.availability_of(&chapters).expect("availability"),
            vec![(chapter(1), Availability::Downloaded)]
        );
    });
}

#[test]
fn a_chapter_that_is_not_downloaded_is_not_downloaded() {
    on_runtime(async {
        let (_api, _rig, reading) = two_pages().await;
        assert_eq!(opened(&reading, 2), Opened::NotDownloaded);
        assert_eq!(
            reading.availability(&chapter(2)).expect("availability"),
            Availability::NotDownloaded
        );
    });
}

#[test]
fn a_chapter_that_is_not_done_is_not_downloaded() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        let reading = Reading::new(Arc::clone(&rig.downloads), Arc::new(Shelf::default()));
        assert_eq!(opened(&reading, 1), Opened::NotDownloaded);
        assert_eq!(
            reading.availability(&chapter(1)).expect("availability"),
            Availability::NotDownloaded
        );
    });
}

#[test]
fn a_deleted_file_is_damaged_and_pauses_the_chapter() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        std::fs::remove_file(rig.file(1, "pages/0002.webp")).expect("remove");
        let found = opened(&reading, 1);
        assert_eq!(
            found,
            Opened::Damaged(Damage::Files(vec![name("pages/0002.webp")]))
        );
        assert_eq!(rig.state(1), Some(State::Paused));
        assert_eq!(opened(&reading, 1), Opened::NotDownloaded);
    });
}

#[test]
fn a_file_cut_short_is_damaged_and_pauses_the_chapter() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        write_file(&rig.file(1, "pages/0001.webp"), 2);
        let found = opened(&reading, 1);
        assert_eq!(
            found,
            Opened::Damaged(Damage::Files(vec![name("pages/0001.webp")]))
        );
        assert_eq!(rig.state(1), Some(State::Paused));
    });
}

#[test]
fn a_temporary_file_beside_the_pages_is_never_served() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        write_file(&rig.directory.path().join(".partial").join("x-9.part"), 4);
        let ready = ready(&reading);
        let partial = rig.directory.path().join(".partial");
        assert!(
            ready
                .files()
                .iter()
                .all(|file| !file.path().starts_with(&partial))
        );
        assert_eq!(ready.files().len(), 2);
    });
}

#[test]
fn a_missing_manifest_is_damaged_and_pauses_the_chapter() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        let empty = Reading::new(Arc::clone(&rig.downloads), Arc::new(Shelf::default()));
        assert_eq!(opened(&empty, 1), Opened::Damaged(Damage::Manifest));
        assert_eq!(rig.state(1), Some(State::Paused));
        assert_eq!(opened(&reading, 1), Opened::NotDownloaded);
    });
}

#[test]
fn a_manifest_that_does_not_fit_the_files_is_damaged() {
    on_runtime(async {
        let (_api, rig, _reading) = two_pages().await;
        let shelf = Shelf::default();
        shelf.keep(1, page_images(&[("http://x/1".to_owned(), None)]));
        let reading = Reading::new(Arc::clone(&rig.downloads), Arc::new(shelf));
        assert_eq!(opened(&reading, 1), Opened::Damaged(Damage::Manifest));
    });
}

#[test]
fn a_text_chapter_opens_with_no_file() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut body = images(1, &book(AKIRA), &[]);
        body["data"]["contentType"] = "text".into();
        body["data"]["content"] = "# Hi".into();
        mount(&api, 1, &body).await;
        let shelf = Arc::new(Shelf::default());
        shelf.keep(
            1,
            ChapterContent::Text {
                format: TextFormat::Plain,
                content: "# Hi".to_owned(),
            },
        );
        let (_rig, reading) = downloaded(&api, shelf).await;
        let ready = ready(&reading);
        assert!(ready.files().is_empty());
        assert!(matches!(
            ready.manifest().content,
            ChapterContent::Text { .. }
        ));
    });
}

#[test]
fn a_document_opens_with_its_one_file() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let raw = Raw::start();
        raw.serve("/book.epub", vec![raw::whole(b"PK\x03\x04-bytes")]);
        let mut body = images(1, &book(AKIRA), &[]);
        body["data"]["contentType"] = "document".into();
        body["data"]["documentPath"] = raw.url("/book.epub").into();
        body["data"]["documentFormat"] = "epub".into();
        mount(&api, 1, &body).await;
        let shelf = Arc::new(Shelf::default());
        shelf.keep(
            1,
            ChapterContent::Document {
                format: DocumentFormat::Epub,
                url: raw.url("/book.epub"),
                size_bytes: None,
            },
        );
        let (rig, reading) = downloaded(&api, shelf).await;
        let file = ready(&reading).page(0).cloned().expect("file");
        assert_eq!(file.path(), rig.file(1, "document.epub"));
        assert_eq!(file.length(), ByteCount::new(10));
    });
}

#[test]
fn availability_follows_the_record_and_is_watched() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        let mut watch = reading.watch(&chapter(1));
        assert_eq!(watch.current(), Availability::Downloaded);
        let selection = gatuno_downloads::Selection::Chapters(vec![chapter(1)]);
        let removing = rig
            .downloads
            .apply(gatuno_downloads::Request::Delete, &selection);
        removing.await.expect("delete");
        assert_eq!(watch.changed().await, Some(Availability::NotDownloaded));
        assert_eq!(
            reading.watch(&chapter(1)).current(),
            Availability::NotDownloaded
        );
    });
}

#[test]
fn a_symlink_or_a_directory_under_the_final_name_is_damaged() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        let target = rig.directory.path().join("elsewhere");
        write_file(&target, 6);
        let first = rig.file(1, "pages/0001.webp");
        std::fs::remove_file(&first).expect("remove");
        std::os::unix::fs::symlink(&target, &first).expect("link");
        let found = opened(&reading, 1);
        assert_eq!(
            found,
            Opened::Damaged(Damage::Files(vec![name("pages/0001.webp")]))
        );
        assert_eq!(rig.state(1), Some(State::Paused));
    });
}

#[test]
fn a_directory_under_the_final_name_is_damaged() {
    on_runtime(async {
        let (_api, rig, reading) = two_pages().await;
        let second = rig.file(1, "pages/0002.webp");
        std::fs::remove_file(&second).expect("remove");
        std::fs::create_dir(&second).expect("directory");
        let found = opened(&reading, 1);
        assert_eq!(
            found,
            Opened::Damaged(Damage::Files(vec![name("pages/0002.webp")]))
        );
    });
}

#[test]
fn the_files_of_a_long_chapter_are_in_page_order() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let raw = Raw::start();
        let urls = pages(&raw, 1, 14);
        mount(&api, 1, &images(1, &book(AKIRA), &urls)).await;
        let shelf = Arc::new(Shelf::default());
        shelf.keep(1, page_images(&urls));
        let (_rig, reading) = downloaded(&api, shelf).await;
        let ready = ready(&reading);
        assert_eq!(ready.files().len(), 14);
        ready
            .files()
            .iter()
            .enumerate()
            .for_each(|(place, file)| in_place(place, file));
    });
}

/// The file at index `position` is page `position + 1`, by its name and by its bytes.
fn in_place(position: usize, file: &DownloadedFile) {
    let number = position.saturating_add(1);
    let expected = format!("page-{number}");
    assert_eq!(
        std::fs::read(file.path()).expect("bytes"),
        expected.as_bytes()
    );
    assert_eq!(file.name().as_str(), format!("pages/{number:04}.webp"));
}

/// Manifests under which the user of the session changes while one is read: the cache of
/// `content` then answers for the new user.
#[derive(Debug)]
struct Switching {
    users: Arc<Users>,
    answer: Option<Manifest>,
}

impl StoredManifests for Switching {
    fn get(&self, _: &ChapterId) -> Result<Option<Manifest>, StoreFailure> {
        self.users.sign_in(&user('2'));
        Ok(self.answer.clone())
    }
}

/// A chapter of one page that user 1 downloaded, and the session they are in.
fn downloaded_by_one() -> (tempfile::TempDir, Arc<Downloads>, Arc<Users>) {
    let users = Users::guest();
    users.sign_in(&user('1'));
    let (library, pins) = (Library::new(2), Arc::new(Pins::default()));
    library.shelve(&book(AKIRA), &[chapter(1)]);
    let directory = tempfile::tempdir().expect("directory");
    let with = (directory.path(), Arc::clone(&users));
    let downloads = built_for(store(), (&library, &pins), with);
    let fixture = Fixture {
        downloads,
        library,
        pins,
        directory,
    };
    fixture.queue(&[1]);
    fixture.report(1, Event::Started);
    fixture.store_files(1, &[("pages/0001.webp", 6)]);
    fixture.report(1, Event::Finished);
    let Fixture {
        downloads,
        directory,
        ..
    } = fixture;
    (directory, Arc::new(downloads), users)
}

#[test]
fn a_change_of_user_while_the_manifest_is_read_neither_opens_nor_pauses_the_download() {
    let held = Shelf::default();
    held.keep(
        1,
        page_images(&[("https://cdn.example/1".to_owned(), None)]),
    );
    let found = held.get(&chapter(1)).expect("manifest");
    for answer in [None, found] {
        let (_directory, downloads, users) = downloaded_by_one();
        assert_eq!(downloads.state(&chapter(1)), Ok(Some(State::Done)));
        let switching = Switching {
            users: Arc::clone(&users),
            answer,
        };
        let reading = Reading::new(Arc::clone(&downloads), Arc::new(switching));

        assert_eq!(opened(&reading, 1), Opened::NotDownloaded);

        users.sign_in(&user('1'));
        assert_eq!(downloads.state(&chapter(1)), Ok(Some(State::Done)));
    }
}
