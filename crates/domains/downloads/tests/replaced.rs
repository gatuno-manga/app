//! A chapter whose files were replaced on the server between two tries fetches the replaced ones
//! again and never mixes two versions (`DOWN-C23`, #951).
//!
//! The api, the manifests of `content`, the client, the disk and the engine are the real ones.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use gatuno_downloads::{
    ByteCount, Failure, Progress, RESUMABLE, Record, Request, Selection, State,
};
use gatuno_testkit::HttpMock;

use common::raw::{self, Gate, Raw};
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, until};
use common::storage::{Edition, Storage};
use common::{AKIRA, book, chapter};

/// The pages of the first version: the path, and the bytes it serves.
const FIRST: (&str, &[u8]) = ("/a.webp", b"a");
const SECOND: (&str, &[u8]) = ("/b.webp", b"bb");
const THIRD: (&str, &[u8]) = ("/c.webp", b"ccc");
/// The page that takes the place of `SECOND`, with as many bytes.
const SECOND_NEW: (&str, &[u8]) = ("/b2.webp", b"BB");
const ADDED: (&str, &[u8]) = ("/x.webp", b"xxxx");

/// Chapter 1, with the pages `raw` serves.
struct Case {
    api: HttpMock,
    raw: Raw,
    rig: Rig,
}

async fn publish(api: &HttpMock, pages: &[(String, Option<u64>)]) {
    api.reset().await.expect("reset");
    mount(api, 1, &images(1, &book(AKIRA), pages)).await;
}

fn page_name(position: usize) -> String {
    format!("pages/{:04}.webp", position.saturating_add(1))
}

impl Case {
    async fn list(&self, pages: &[(&str, &[u8])]) {
        let listed = pages.iter().map(|page| (self.raw.url(page.0), None));
        publish(&self.api, &listed.collect::<Vec<_>>()).await;
    }

    async fn ask(&self, asked: Request) {
        let one = Selection::Chapters(vec![chapter(1)]);
        let applied = self.rig.downloads.apply(asked, &one).await;
        applied.expect("applied");
    }

    async fn drain(&self) {
        self.rig.drain().await.expect("the run ends");
    }

    async fn retry(&self) {
        self.ask(Request::Retry).await;
        self.drain().await;
    }

    fn record(&self) -> Record {
        let record = self.rig.downloads.record(&chapter(1)).expect("record");
        record.expect("held")
    }

    /// The chapter is done and its files are these, and no other.
    fn assert_pages(&self, pages: &[(&str, &[u8])]) {
        assert_eq!(self.rig.state(1), Some(State::Done));
        let files = self.record().files;
        let found: Vec<_> = files.iter().map(|file| file.length).collect();
        let bytes = |page: &(&str, &[u8])| u64::try_from(page.1.len()).ok().map(ByteCount::new);
        assert_eq!(found, pages.iter().map(bytes).collect::<Vec<_>>());
        let stored = |position| std::fs::read(self.rig.file(1, &page_name(position)));
        let read: Vec<_> = (0..pages.len())
            .map(|each| stored(each).expect("page"))
            .collect();
        assert_eq!(read, pages.iter().map(|page| page.1).collect::<Vec<_>>());
        let on_disk = std::fs::read_dir(self.rig.file(1, "pages")).expect("pages");
        assert_eq!(on_disk.count(), pages.len(), "a file of the old version");
    }

    /// How many requests each of the pages got.
    fn hits(&self, pages: &[(&str, &[u8])]) -> Vec<usize> {
        pages.iter().map(|page| self.raw.hits(page.0)).collect()
    }
}

/// Chapter 1 with the pages `FIRST`, `SECOND` and `THIRD`, of which the last one failed: two are finished.
async fn begun() -> Case {
    let (api, raw) = (HttpMock::start().await, Raw::start());
    for page in [FIRST, SECOND, SECOND_NEW, ADDED] {
        raw.serve(page.0, vec![raw::whole(page.1)]);
    }
    raw.serve(THIRD.0, vec![raw::status(404), raw::whole(THIRD.1)]);
    let rig = rig(Setup::on(&api.uri()));
    let case = Case { api, raw, rig };
    case.list(&[FIRST, SECOND, THIRD]).await;
    case.rig.queue(&[1]).await;
    case.drain().await;
    assert_eq!(case.rig.state(1), Some(State::Failed(Failure::NotFound)));
    let finished = case
        .record()
        .files
        .into_iter()
        .filter_map(|file| file.length);
    assert_eq!(finished.count(), 2);
    case
}

#[test]
fn a_replaced_page_is_fetched_again_and_the_others_are_kept() {
    on_runtime(async {
        let case = begun().await;
        case.list(&[FIRST, SECOND_NEW, THIRD]).await;
        case.retry().await;
        case.assert_pages(&[FIRST, SECOND_NEW, THIRD]);
        assert_eq!(case.hits(&[FIRST, SECOND, SECOND_NEW]), [1, 1, 1]);
    });
}

#[test]
fn a_page_put_in_the_middle_fetches_every_page_from_its_place_on() {
    on_runtime(async {
        let case = begun().await;
        let gate = Gate::new();
        let held = raw::paused(&THIRD.1[..1], &THIRD.1[1..], &gate);
        case.raw.serve(THIRD.0, vec![held]);
        case.list(&[FIRST, ADDED, SECOND, THIRD]).await;
        case.ask(Request::Retry).await;
        let running = case.rig.start();
        until("the last page is on its way", || gate.reached()).await;
        // Three of the four pages of the new list.
        let progress = State::Running(Progress::new(3, 4));
        assert_eq!(case.rig.state(1), Some(progress));
        gate.open();
        until("done", || case.rig.is(1, State::Done)).await;
        case.rig.engine.cancel(&case.rig.engine.scope());
        running.await.expect("joined").expect("the run ends");
        case.assert_pages(&[FIRST, ADDED, SECOND, THIRD]);
        assert_eq!(case.hits(&[FIRST, ADDED, SECOND]), [1, 1, 2]);
    });
}

#[test]
fn a_chapter_with_fewer_pages_loses_the_files_it_no_longer_names() {
    on_runtime(async {
        let case = begun().await;
        case.list(&[FIRST]).await;
        case.retry().await;
        case.assert_pages(&[FIRST]);
        assert_eq!(case.hits(&[FIRST]), [1]);
    });
}

/// The same paths at `urls`, which answers no page but the last.
async fn keeps_its_pages(case: &Case, urls: [String; 3]) {
    let listed = urls.map(|url| (url, None));
    publish(&case.api, &listed).await;
    case.retry().await;
    case.assert_pages(&[FIRST, SECOND, THIRD]);
    assert_eq!(case.hits(&[FIRST, SECOND]), [1, 1]);
}

#[test]
fn another_query_at_the_same_path_keeps_the_files() {
    on_runtime(async {
        let case = begun().await;
        let signed = |page: (&str, &[u8])| format!("{}?signature=2#top", page.0);
        case.raw.serve(
            &format!("{}?signature=2", THIRD.0),
            vec![raw::whole(THIRD.1)],
        );
        let urls = [FIRST, SECOND, THIRD].map(|page| case.raw.url(&signed(page)));
        keeps_its_pages(&case, urls).await;
        assert_eq!(case.raw.hits("/a.webp?signature=2"), 0);
    });
}

#[test]
fn another_host_at_the_same_path_keeps_the_files() {
    on_runtime(async {
        let case = begun().await;
        let other = Raw::start();
        other.serve(FIRST.0, vec![raw::whole(b"other")]);
        other.serve(SECOND.0, vec![raw::whole(b"other")]);
        other.serve(THIRD.0, vec![raw::whole(THIRD.1)]);
        keeps_its_pages(&case, [FIRST, SECOND, THIRD].map(|page| other.url(page.0))).await;
        assert_eq!((other.hits(FIRST.0), other.hits(THIRD.0)), (0, 1));
    });
}

#[test]
fn another_stated_size_at_the_same_path_fetches_the_file_again() {
    on_runtime(async {
        let case = begun().await;
        case.raw.serve(SECOND.0, vec![raw::whole(b"bigger")]);
        let listed = [
            (case.raw.url(FIRST.0), Some(1)),
            (case.raw.url(SECOND.0), Some(6)),
            (case.raw.url(THIRD.0), Some(3)),
        ];
        publish(&case.api, &listed).await;
        case.retry().await;
        case.assert_pages(&[FIRST, (SECOND.0, b"bigger"), THIRD]);
        assert_eq!(case.hits(&[FIRST]), [1]);
    });
}

#[test]
fn a_resume_after_a_pause_fetches_the_replaced_page() {
    on_runtime(async {
        let case = begun().await;
        let gate = Gate::new();
        case.raw.serve(
            THIRD.0,
            vec![raw::paused(&THIRD.1[..1], &THIRD.1[1..], &gate)],
        );
        case.ask(Request::Retry).await;
        let running = case.rig.start();
        until("the last page is on its way", || gate.reached()).await;
        case.ask(Request::Pause).await;
        gate.open();
        case.list(&[FIRST, SECOND_NEW, THIRD]).await;
        case.raw.serve(THIRD.0, vec![raw::whole(THIRD.1)]);
        case.ask(Request::Resume).await;
        until("done", || case.rig.is(1, State::Done)).await;
        case.rig.engine.cancel(&case.rig.engine.scope());
        running.await.expect("joined").expect("the run ends");
        case.assert_pages(&[FIRST, SECOND_NEW, THIRD]);
        assert_eq!(case.hits(&[FIRST, SECOND_NEW]), [1, 1]);
    });
}

/// A request that a done chapter may refuse, then a run.
async fn ask_and_run(case: &Case, asked: Request) {
    let one = Selection::Chapters(vec![chapter(1)]);
    case.rig.downloads.apply(asked, &one).await.ok();
    case.drain().await;
}

#[test]
fn a_chapter_that_is_done_is_not_checked() {
    on_runtime(async {
        let case = begun().await;
        case.retry().await;
        case.list(&[ADDED]).await;
        ask_and_run(&case, Request::Download).await;
        ask_and_run(&case, Request::Resume).await;
        ask_and_run(&case, Request::Retry).await;
        case.assert_pages(&[FIRST, SECOND, THIRD]);
        let asked = case.api.server().received_requests().await;
        assert_eq!(asked.expect("recorded").len(), 0);
    });
}

fn sql(case: &Case, statement: &str) {
    let connection = case.rig.database.connection();
    let done = connection.execute_batch(statement);
    drop(connection);
    done.expect("sql");
}

/// A download paused before the addresses were kept has no path to compare.
#[test]
fn a_file_with_no_known_path_is_fetched_again() {
    on_runtime(async {
        let case = begun().await;
        sql(&case, "UPDATE downloads_chapters SET snapshot = NULL");
        case.retry().await;
        case.assert_pages(&[FIRST, SECOND, THIRD]);
        assert_eq!(case.hits(&[FIRST, SECOND]), [2, 2]);
    });
}

/// The replaced file loses its length before the addresses of the new plan are kept: kept first,
/// a stop in between would leave the old file under the new address.
#[test]
fn a_stop_while_the_replaced_file_is_forgotten_never_keeps_it_as_the_new_one() {
    on_runtime(async {
        let case = begun().await;
        sql(
            &case,
            "CREATE TRIGGER refuse BEFORE INSERT ON downloads_files \
             WHEN NEW.name = 'pages/0002.webp' AND NEW.length IS NULL \
             BEGIN SELECT RAISE(ABORT, 'refused'); END",
        );
        case.list(&[FIRST, SECOND_NEW, THIRD]).await;
        case.retry().await;
        assert_ne!(case.rig.state(1), Some(State::Done));
        sql(&case, "DROP TRIGGER refuse");
        case.rig.downloads.reconcile().expect("reconcile");
        case.drain().await;
        case.assert_pages(&[FIRST, SECOND_NEW, THIRD]);
    });
}

fn document(seed: u8) -> Edition {
    let size = usize::try_from(RESUMABLE.get())
        .expect("size")
        .saturating_mul(2);
    let mut bytes = b"%PDF-".to_vec();
    bytes.resize(size, seed);
    Edition {
        bytes,
        named: "ETag: \"one\"\r\n".to_owned(),
    }
}

async fn publish_document(api: &HttpMock, url: String) {
    api.reset().await.expect("reset");
    let mut body = images(1, &book(AKIRA), &[]);
    body["contentType"] = "document".into();
    body["documentPath"] = url.into();
    body["documentFormat"] = "pdf".into();
    mount(api, 1, &body).await;
}

/// Chapter 1 is the document `old` serves, paused with its first half saved.
async fn stopped_document(old: &Storage, (api, raw): (HttpMock, Raw)) -> Case {
    publish_document(&api, raw.url("/d1.pdf")).await;
    let cut = usize::try_from(RESUMABLE.get())
        .expect("size")
        .saturating_add(5);
    let gate: Arc<Gate> = old.hold(cut);
    let rig = rig(Setup::on(&api.uri()));
    let case = Case { api, raw, rig };
    case.rig.queue(&[1]).await;
    let running = case.rig.start();
    let mid_file = || gate.reached() && case.rig.writing.bytes() == cut;
    until("mid-file", mid_file).await;
    case.ask(Request::Pause).await;
    case.rig.engine.cancel(&case.rig.engine.scope());
    running.await.expect("joined").expect("the run ends");
    gate.open();
    case
}

#[test]
fn a_partly_fetched_document_that_was_replaced_starts_over() {
    on_runtime(async {
        let (api, raw) = (HttpMock::start().await, Raw::start());
        let old = Storage::at(&raw, "/d1.pdf", document(1));
        let new = Storage::at(&raw, "/d2.pdf", document(2));
        let case = stopped_document(&old, (api, raw)).await;
        publish_document(&case.api, case.raw.url("/d2.pdf")).await;
        case.ask(Request::Resume).await;
        case.drain().await;
        let saved = std::fs::read(case.rig.file(1, "document.pdf")).expect("document");
        assert!(saved == document(2).bytes, "not the new document");
        assert_eq!(new.asked(), [None]);
    });
}
