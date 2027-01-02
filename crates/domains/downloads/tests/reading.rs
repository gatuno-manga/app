//! A downloaded chapter as a reading source (`DOWN-C19`): chapters the engine really downloaded
//! are opened back, and every way a done chapter can be damaged is reported and paused.

#![cfg(test)]

pub mod common;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_content::{Chapter, ChapterContent, ChapterKind, DocumentFormat, Manifest, PageImage};
use gatuno_content::{ImageMetadata, ScanGroup, ServerRead, TextFormat, Unfinished};
use gatuno_core::ChapterId;
use gatuno_downloads::{
    Availability, ByteCount, Damage, Downloaded, DownloadedFile, Downloads, Event, Opened, Reading,
    Request, Selection, State, StoreFailure, StoredManifests,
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
            scan_groups: Vec::new(),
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

/// The chapter as the server has it after it was replaced, as the cache of `content` has it.
fn replaced(content: ChapterContent) -> Arc<Shelf> {
    let shelf = Shelf::default();
    shelf.keep(1, content);
    Arc::new(shelf)
}

fn other_pages(count: u32) -> ChapterContent {
    let address = |each| (format!("http://x/new-{each}.webp"), None);
    page_images(&(1..=count).map(address).collect::<Vec<_>>())
}

/// What the chapter opens with over `stored`, which must be a whole copy.
fn opened_over(rig: &Rig, stored: Arc<Shelf>) -> Box<Downloaded> {
    ready(&Reading::new(Arc::clone(&rig.downloads), stored))
}

fn addresses(content: &ChapterContent) -> Vec<String> {
    match content {
        ChapterContent::Images { pages } => pages.iter().map(|page| page.url.clone()).collect(),
        other => panic!("not images: {other:?}"),
    }
}

/// The copy opens with the pages `own` whichever of `contents` the cache has.
fn opens_as_downloaded(rig: &Rig, contents: [ChapterContent; 5], own: &[String]) {
    for content in contents {
        let found = opened_over(rig, replaced(content));
        assert_eq!(addresses(&found.manifest().content), own);
        assert_eq!(found.manifest().chapter.kind, ChapterKind::Image);
        assert_eq!(found.files().len(), 2);
        assert_eq!(rig.state(1), Some(State::Done));
    }
}

#[test]
fn a_finished_download_opens_with_its_own_pages_whatever_the_cache_has_now() {
    on_runtime(async {
        let (api, rig, reading) = two_pages().await;
        let own = addresses(&ready(&reading).manifest().content);
        let requests = api.requests_without_probe().await.len();
        let now = [
            other_pages(3),
            other_pages(1),
            other_pages(2),
            ChapterContent::Text {
                format: TextFormat::Plain,
                content: "moved".to_owned(),
            },
            ChapterContent::NotReady(Unfinished::Processing),
        ];
        rig.library.set_server(Server::Unreachable);
        opens_as_downloaded(&rig, now, &own);
        assert_eq!(api.requests_without_probe().await.len(), requests);
    });
}

#[test]
fn a_resumed_broken_download_is_opened_with_the_pages_it_was_resumed_with() {
    on_runtime(async {
        let (api, rig, reading) = two_pages().await;
        std::fs::remove_file(rig.file(1, "pages/0001.webp")).expect("removed");
        assert!(matches!(
            opened(&reading, 1),
            Opened::Damaged(Damage::Files(_))
        ));
        let raw = Raw::start();
        let urls = pages(&raw, 1, 3);
        api.reset().await.expect("reset");
        mount(&api, 1, &images(1, &book(AKIRA), &urls)).await;
        let selection = Selection::Chapters(vec![chapter(1)]);
        let resumed = rig.downloads.apply(Request::Resume, &selection).await;
        resumed.expect("resume");
        until("the chapter is done", || rig.is(1, State::Done)).await;
        let found = opened_over(&rig, replaced(other_pages(2)));
        assert_eq!(addresses(&found.manifest().content).len(), 3);
        assert_eq!(found.files().len(), 3);
    });
}

/// A download from before snapshots were kept.
fn forget_the_snapshot(rig: &Rig) {
    let connection = rig.database.connection();
    let changed = connection.execute("UPDATE downloads_chapters SET snapshot = NULL", []);
    drop(connection);
    assert_eq!(changed.expect("update"), 1);
}

#[test]
fn an_older_download_takes_the_stored_manifest_on_its_first_open_and_keeps_it() {
    on_runtime(async {
        let (_api, rig, _reading) = two_pages().await;
        forget_the_snapshot(&rig);
        // The pages of the files are six bytes each.
        let first = opened_over(&rig, replaced(sized(other_pages(2), [Some(6), Some(6)])));
        let adopted = addresses(&first.manifest().content);
        assert_eq!(adopted, addresses(&other_pages(2)));
        let later = opened_over(&rig, replaced(other_pages(5)));
        assert_eq!(addresses(&later.manifest().content), adopted);
    });
}

#[test]
fn an_older_download_takes_no_address_unless_every_size_proves_it() {
    unproven_sizes_give_no_address([None, None]);
    unproven_sizes_give_no_address([Some(6), None]);
}

fn unproven_sizes_give_no_address(sizes: [Option<u64>; 2]) {
    on_runtime(async {
        let (_api, rig, _reading) = two_pages().await;
        forget_the_snapshot(&rig);
        let found = opened_over(&rig, replaced(sized(other_pages(2), sizes)));
        let content = &found.manifest().content;
        assert_eq!(addresses(content), ["", ""]);
        // The rest of the stored manifest is kept.
        assert_eq!(content, &unaddressed(sized(other_pages(2), sizes)));
    });
}

fn unaddressed(mut content: ChapterContent) -> ChapterContent {
    let ChapterContent::Images { pages } = &mut content else {
        panic!("not images: {content:?}");
    };
    for page in pages {
        page.url.clear();
    }
    content
}

/// `content` with these sizes stated for its pages.
fn sized(mut content: ChapterContent, sizes: [Option<u64>; 2]) -> ChapterContent {
    let ChapterContent::Images { pages } = &mut content else {
        panic!("not images: {content:?}");
    };
    for (page, size) in pages.iter_mut().zip(sizes) {
        page.metadata = size.map(metadata);
    }
    content
}

fn metadata(size: u64) -> ImageMetadata {
    ImageMetadata {
        width: 1,
        height: 1,
        size_bytes: Some(size),
        mime_type: None,
        blur_hash: None,
        dominant_color: None,
        p_hash: None,
        entropy: None,
        format_origin: None,
    }
}

#[test]
fn an_older_download_whose_manifest_was_replaced_opens_from_its_files() {
    on_runtime(async {
        let (_api, rig, _reading) = two_pages().await;
        forget_the_snapshot(&rig);
        let found = opened_over(&rig, replaced(other_pages(3)));
        assert_eq!(addresses(&found.manifest().content), ["", ""]);
        assert_eq!(found.files().len(), 2);
        assert_eq!(rig.state(1), Some(State::Done));
    });
}

#[test]
fn an_older_download_takes_no_metadata_of_a_page_of_another_size() {
    on_runtime(async {
        let (_api, rig, _reading) = two_pages().await;
        forget_the_snapshot(&rig);
        let content = sized(other_pages(2), [None, Some(999)]);
        let found = opened_over(&rig, replaced(content));
        assert_eq!(addresses(&found.manifest().content), ["", ""]);
    });
}

#[test]
fn a_text_chapter_opens_with_no_file() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut body = images(1, &book(AKIRA), &[]);
        body["contentType"] = "text".into();
        body["content"] = "# Hi".into();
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
        body["contentType"] = "document".into();
        body["documentPath"] = raw.url("/book.epub").into();
        body["documentFormat"] = "epub".into();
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

/// A resumed download plans again over its own finished files: they are no other record's, so
/// the new version takes their place and does not go into a folder of its own.
#[test]
fn a_resume_with_a_new_version_stays_in_its_own_folder() {
    on_runtime(async {
        let (api, rig, reading) = two_pages().await;
        std::fs::remove_file(rig.file(1, "pages/0001.webp")).expect("removed");
        assert!(matches!(
            opened(&reading, 1),
            Opened::Damaged(Damage::Files(_))
        ));
        let raw = Raw::start();
        let urls = pages(&raw, 7, 2);
        api.reset().await.expect("reset");
        mount(&api, 1, &images(1, &book(AKIRA), &urls)).await;
        resume_and_finish(&rig).await;
        let record = rig.downloads.record(&chapter(1)).expect("record");
        let names: Vec<_> = record
            .expect("held")
            .files
            .into_iter()
            .map(|each| each.name)
            .collect();
        assert_eq!(names, [name("pages/0001.webp"), name("pages/0002.webp")]);
    });
}

async fn resume_and_finish(rig: &Rig) {
    let selection = Selection::Chapters(vec![chapter(1)]);
    let resumed = rig.downloads.apply(Request::Resume, &selection).await;
    resumed.expect("resume");
    until("the chapter is done", || rig.is(1, State::Done)).await;
}

/// The credits and the kind of the copy, over a stored manifest of another kind and other
/// credits.
#[test]
fn the_copy_keeps_its_credits_and_its_kind() {
    on_runtime(async {
        let (api, rig, _reading) = two_pages().await;
        serve_credited_chapter_two(&api).await;
        rig.queue(&[2]).await;
        let _engine = rig.start();
        until("the chapter is done", || rig.is(2, State::Done)).await;
        let stored = Arc::new(Shelf::default());
        stored.keep(
            2,
            ChapterContent::Text {
                format: TextFormat::Plain,
                content: "x".to_owned(),
            },
        );
        let found = opened_chapter_two(&rig, stored);
        let manifest = found.manifest();
        let credited: Vec<_> = manifest.scan_groups.iter().map(ScanGroup::name).collect();
        assert_eq!(credited, ["First"]);
        assert_eq!(manifest.chapter.kind, ChapterKind::Image);
    });
}

/// Chapter 2, of one page, credited to a group.
async fn serve_credited_chapter_two(api: &HttpMock) {
    let raw = Raw::start();
    let path = pages(&raw, 8, 1);
    let mut body = images(2, &book(AKIRA), &path);
    body["scanGroups"] = serde_json::json!([{"id": "1", "name": "First", "url": null}]);
    api.reset().await.expect("reset");
    mount(api, 2, &body).await;
    // The raw server stays for the transfer.
    std::mem::forget(raw);
}

fn opened_chapter_two(rig: &Rig, stored: Arc<Shelf>) -> Box<Downloaded> {
    let reading = Reading::new(Arc::clone(&rig.downloads), stored);
    match reading.open(&chapter(2)).expect("open") {
        Opened::Ready(found) => found,
        other => panic!("not opened: {other:?}"),
    }
}
