//! A chapter another owner finished is not fetched again (#776): the files on disk are taken when
//! the manifest the server gives the second owner names the same files with the same sizes, and
//! only then. The manifest is always asked for under the session of the second owner, so a user
//! the server refuses gets nothing.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use gatuno_downloads::{Drained, Failure, Link, Request, Selection, State};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;

use common::fakes::Switch;
use common::raw::{self, Raw, whole};
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, route};
use common::{AKIRA, Users, book, chapter, user};

const FIRST: &str = "pages/0001.webp";
const SECOND: &str = "pages/0002.webp";

/// Chapter 1, two pages, done for user 1; user 2 is signed in and has no record.
struct Case {
    api: HttpMock,
    raw: Raw,
    rig: Rig,
    users: Arc<Users>,
}

impl Case {
    fn pages(&self, sizes: [Option<u64>; 2]) -> Vec<(String, Option<u64>)> {
        let urls = [self.raw.url("/p1.webp"), self.raw.url("/p2.webp")];
        urls.into_iter().zip(sizes).collect()
    }

    async fn drain(&self) {
        self.rig.queue(&[1]).await;
        assert_eq!(self.rig.drain().await, Ok(Drained::Idle));
    }

    /// The server now answers the manifest with these sizes.
    async fn manifest(&self, sizes: [Option<u64>; 2]) {
        self.api.reset().await.expect("reset");
        let body = images(1, &book(AKIRA), &self.pages(sizes));
        mount(&self.api, 1, &body).await;
    }

    async fn delete(&self) {
        let selection = Selection::Chapters(vec![chapter(1)]);
        let deleted = self.rig.downloads.apply(Request::Delete, &selection).await;
        deleted.expect("delete");
    }

    fn hits(&self) -> [usize; 2] {
        [self.raw.hits("/p1.webp"), self.raw.hits("/p2.webp")]
    }

    fn read(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.rig.file(1, name)).expect("the file")
    }
}

/// User 1 signed in, and no chapter yet.
async fn case() -> Case {
    let api = HttpMock::start().await;
    let raw = Raw::start();
    let users = Users::guest();
    users.sign_in(&user('1'));
    let rig = rig(Setup {
        users: Some(Arc::clone(&users)),
        // A reset of the server drops its health answer too: the probe of the client then fails,
        // and must not hold a chapter.
        reach: Some(Switch::new(Link::Reachable)),
        ..Setup::on(&api.uri())
    });
    Case {
        api,
        raw,
        rig,
        users,
    }
}

async fn finished_by_the_first(sizes: [Option<u64>; 2]) -> Case {
    let case = case().await;
    case.raw.serve("/p1.webp", vec![whole(b"one")]);
    case.raw.serve("/p2.webp", vec![whole(b"two!")]);
    case.manifest(sizes).await;
    case.drain().await;
    assert_eq!(case.rig.state(1), Some(State::Done));
    assert_eq!(case.hits(), [1, 1]);
    case.users.sign_in(&user('2'));
    case
}

const SIZES: [Option<u64>; 2] = [Some(3), Some(4)];

#[test]
fn a_second_owner_takes_the_files_the_manifest_matches() {
    on_runtime(async {
        let case = finished_by_the_first(SIZES).await;
        case.manifest(SIZES).await;
        case.drain().await;
        assert!(case.rig.is(1, State::Done));
        assert_eq!(case.hits(), [1, 1]);
        // The manifest was asked for by the second owner too.
        assert_eq!(case.api.requests_without_probe().await.len(), 1);
        let totals = case.rig.downloads.totals().expect("totals");
        assert_eq!((totals.files, totals.size.get()), (2, 7));
        // The record is the second owner's own: the first one's delete leaves it whole.
        case.users.sign_in(&user('1'));
        let selection = Selection::Chapters(vec![chapter(1)]);
        let deleted = case.rig.downloads.apply(Request::Delete, &selection).await;
        deleted.expect("delete");
        case.users.sign_in(&user('2'));
        assert_eq!(case.read(SECOND), b"two!");
        assert!(case.rig.is(1, State::Done));
    });
}

#[test]
fn a_second_owner_the_server_refuses_gets_nothing() {
    on_runtime(async {
        let case = finished_by_the_first(SIZES).await;
        case.api.reset().await.expect("reset");
        let target = format!("/chapters/{}", chapter(1).as_str());
        route(&case.api, &target, ResponseTemplate::new(404)).await;
        case.drain().await;
        assert!(case.rig.is(1, State::Failed(Failure::NotFound)));
        let record = case.rig.downloads.record(&chapter(1)).expect("record");
        assert!(record.expect("held").files.is_empty());
    });
}

#[test]
fn a_manifest_with_another_size_fetches_every_file() {
    on_runtime(async {
        let case = finished_by_the_first(SIZES).await;
        case.raw.serve("/p1.webp", vec![whole(b"newer")]);
        case.manifest([Some(5), Some(4)]).await;
        case.drain().await;
        assert!(case.rig.is(1, State::Done));
        assert_eq!(case.hits(), [2, 2]);
        assert_eq!(case.read("v2/pages/0001.webp"), b"newer");
        // The first owner's copy is as it was (#983).
        assert_eq!(case.read(FIRST), b"one");
        // A delete frees what only this record had, and leaves the other's files.
        case.delete().await;
        assert!(!case.rig.file(1, "v2/pages/0001.webp").exists());
        assert!(!case.rig.file(1, "v2/pages/0002.webp").exists());
        assert_eq!(case.read(FIRST), b"one");
        assert_eq!(case.read(SECOND), b"two!");
        case.users.sign_in(&user('1'));
        assert!(case.rig.is(1, State::Done));
        case.delete().await;
        assert!(!case.rig.has_directory(1));
    });
}

#[test]
fn a_manifest_that_states_no_size_proves_nothing_and_fetches_every_file() {
    on_runtime(async {
        let case = finished_by_the_first([Some(3), None]).await;
        case.manifest([Some(3), None]).await;
        case.drain().await;
        assert!(case.rig.is(1, State::Done));
        assert_eq!(case.hits(), [2, 2]);
    });
}

#[test]
fn a_file_that_is_gone_from_the_disk_makes_every_file_fetched_again() {
    on_runtime(async {
        let case = finished_by_the_first(SIZES).await;
        std::fs::remove_file(case.rig.file(1, FIRST)).expect("removed");
        case.drain().await;
        assert!(case.rig.is(1, State::Done));
        assert_eq!(case.hits(), [2, 2]);
        assert_eq!(case.read(FIRST), b"one");
    });
}

#[test]
fn a_replaced_page_of_the_same_size_does_not_overwrite_the_first_owners_file() {
    on_runtime(async {
        let case = finished_by_the_first(SIZES).await;
        case.raw.serve("/p1-new.webp", vec![whole(b"new")]);
        case.api.reset().await.expect("reset");
        let mut pages = case.pages(SIZES);
        pages[0].0 = case.raw.url("/p1-new.webp");
        mount(&case.api, 1, &images(1, &book(AKIRA), &pages)).await;
        case.drain().await;
        assert!(case.rig.is(1, State::Done));
        assert_eq!(case.read("v2/pages/0001.webp"), b"new");
        assert_eq!(case.read(FIRST), b"one");
    });
}

/// A document of the second owner, with another file under the same name, goes into `v2/` and is
/// still taken for a document: its type and its first bytes are judged as one.
#[test]
fn a_second_owners_document_in_its_own_folder_is_still_a_document() {
    let kinds = [
        ("pdf", "application/pdf", b"%PDF-1.7 two".as_slice()),
        (
            "pdf",
            "application/octet-stream",
            b"%PDF-1.7 two".as_slice(),
        ),
        ("epub", "application/epub+zip", b"PK\x03\x04 two".as_slice()),
        (
            "epub",
            "application/octet-stream",
            b"PK\x03\x04 two".as_slice(),
        ),
    ];
    for kind in kinds {
        with_and_without_snapshot(kind);
    }
}

fn with_and_without_snapshot(kind: (&str, &str, &[u8])) {
    on_runtime(second_document(kind, Kept::Yes));
    on_runtime(second_document(kind, Kept::Never));
}

#[test]
fn a_captive_page_is_not_taken_for_a_document_in_a_folder() {
    on_runtime(async {
        let case = first_document("pdf").await;
        let address = serve_document(&case, "pdf", ("application/octet-stream", b"<html>"));
        mount_document(&case, "pdf", &address).await;
        case.drain().await;
        assert!(!case.rig.is(1, State::Done));
    });
}

/// Whether the first owner's record has a snapshot, or is from before they were kept.
#[derive(Debug, Clone, Copy)]
enum Kept {
    Yes,
    Never,
}

async fn mount_document(case: &Case, format: &str, address: &str) {
    case.api.reset().await.expect("reset");
    let mut body = images(1, &book(AKIRA), &[]);
    body["contentType"] = "document".into();
    body["documentPath"] = address.into();
    body["documentFormat"] = format.into();
    mount(&case.api, 1, &body).await;
}

fn serve_document(case: &Case, format: &str, (media, bytes): (&str, &[u8])) -> String {
    let path = format!("/second.{format}");
    let head = raw::head(bytes.len(), &format!("Content-Type: {media}\r\n"));
    let answer = vec![raw::Step::Send([head, bytes.to_vec()].concat())];
    case.raw.serve(&path, vec![answer]);
    case.raw.url(&path)
}

/// Chapter 1 as a document, done for user 1; user 2 is signed in.
async fn first_document(format: &str) -> Case {
    let case = case().await;
    let path = format!("/first.{format}");
    let bytes: &[u8] = if format == "pdf" {
        b"%PDF-1.7 one"
    } else {
        b"PK\x03\x04 one"
    };
    case.raw.serve(&path, vec![whole(bytes)]);
    mount_document(&case, format, &case.raw.url(&path)).await;
    case.drain().await;
    assert!(case.rig.is(1, State::Done));
    case.users.sign_in(&user('2'));
    case
}

async fn second_document((format, media, bytes): (&str, &str, &[u8]), kept: Kept) {
    let case = first_document(format).await;
    forget_when(&case, kept);
    let address = serve_document(&case, format, (media, bytes));
    mount_document(&case, format, &address).await;
    case.drain().await;
    assert!(case.rig.is(1, State::Done), "{format} as {media}");
    assert_both_documents(&case, format, bytes);
}

fn forget_when(case: &Case, kept: Kept) {
    if matches!(kept, Kept::Never) {
        let connection = case.rig.database.connection();
        let changed = connection.execute("UPDATE downloads_chapters SET snapshot = NULL", []);
        drop(connection);
        changed.expect("update");
    }
}

fn assert_both_documents(case: &Case, format: &str, second: &[u8]) {
    assert_eq!(case.read(&format!("v2/document.{format}")), second);
    let first = case.read(&format!("document.{format}"));
    assert!(first.ends_with(b"one"));
}
