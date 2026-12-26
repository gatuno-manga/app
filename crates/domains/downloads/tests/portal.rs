//! A captive portal or a proxy that answers 200 with a page of its own (#897): it is never a file of
//! a chapter, and never costs the bytes saved.

#![cfg(test)]

pub mod common;

use std::path::PathBuf;

use gatuno_downloads::{Drained, Failure, FileKind, Limits, Request, Selection, State};
use gatuno_testkit::HttpMock;

use common::raw::Raw;
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, until};
use common::storage::{Edition, Manner, Storage};
use common::{AKIRA, book, chapter, name};

const HTML: Manner = Manner::Portal("text/html; charset=utf-8");
const FAILED: Option<State> = Some(State::Failed(Failure::Server));
const LENGTH: usize = 3_000_000;
const CUT: usize = 2_000_000;

/// What the chapter is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    /// One page, whose size the manifest states.
    Sized,
    /// One page of no known size.
    Unsized,
    /// A document, which never has a size.
    Pdf,
    /// The other kind.
    Epub,
}

const EVERY: [What; 4] = [What::Sized, What::Unsized, What::Pdf, What::Epub];

impl What {
    const fn file(self) -> &'static str {
        match self {
            Self::Sized | Self::Unsized => "pages/0001.webp",
            Self::Pdf => "document.pdf",
            Self::Epub => "document.epub",
        }
    }

    fn bytes(self) -> Vec<u8> {
        let start = FileKind::of(&name(self.file())).magic();
        let mut bytes = start.to_vec();
        bytes.resize(LENGTH, 7);
        bytes
    }

    fn manifest(self, url: String) -> serde_json::Value {
        let size = u64::try_from(LENGTH).ok().filter(|_| self == Self::Sized);
        let mut body = images(1, &book(AKIRA), &[(url.clone(), size)]);
        let format = match self {
            Self::Sized | Self::Unsized => return body,
            Self::Pdf => "pdf",
            Self::Epub => "epub",
        };
        body["data"]["pages"] = serde_json::json!([]);
        body["data"]["contentType"] = "document".into();
        body["data"]["documentPath"] = url.into();
        body["data"]["documentFormat"] = format.into();
        body
    }
}

struct Case {
    what: What,
    storage: Storage,
    rig: Rig,
    _parts: (HttpMock, Raw),
}

async fn case(what: What) -> Case {
    let (api, raw) = (HttpMock::start().await, Raw::start());
    let edition = Edition {
        bytes: what.bytes(),
        named: "ETag: \"one\"\r\n".to_owned(),
    };
    let storage = Storage::at(&raw, "/file.webp", edition);
    mount(&api, 1, &what.manifest(raw.url("/file.webp"))).await;
    let rig = rig(Setup::on(&api.uri()));
    rig.queue(&[1]).await;
    Case {
        what,
        storage,
        rig,
        _parts: (api, raw),
    }
}

/// A case with the first bytes of the file saved.
async fn begun(what: What) -> Case {
    let case = case(what).await;
    let gate = case.storage.hold(CUT);
    let running = case.rig.start();
    until("the bytes are taken", || case.rig.writing.bytes() == CUT).await;
    case.rig.engine.cancel(&case.rig.engine.scope());
    running.await.expect("joined").expect("the run ends");
    gate.open();
    case
}

impl Case {
    async fn drain(&self) {
        assert_eq!(self.rig.drain().await, Ok(Drained::Idle));
    }

    fn asked(&self) -> usize {
        self.storage.asked().len()
    }

    /// The portal goes away and the user tries again.
    async fn ends_after_the_portal(&self) {
        self.storage.behave(Manner::Standard);
        let one = Selection::Chapters(vec![chapter(1)]);
        let retried = self.rig.downloads.apply(Request::Retry, &one).await;
        retried.expect("retried");
        self.drain().await;
        assert_eq!(self.rig.state(1), Some(State::Done), "{:?}", self.what);
        let stored = std::fs::read(self.rig.file(1, self.what.file()));
        let right = stored.expect("the file") == self.what.bytes();
        assert!(right, "{:?}", self.what);
        assert_eq!(self.rig.temporaries(), Vec::<PathBuf>::new());
    }
}

fn assert_failed(case: &Case, left: usize) {
    let (what, state) = (case.what, case.rig.state(1));
    let failed = matches!(state, Some(State::Failed(_)));
    assert!(failed, "{what:?} {state:?}");
    assert!(!case.rig.file(1, what.file()).exists());
    assert_eq!(case.rig.temporaries().len(), left, "{what:?}");
}

async fn first_download(what: What, portal: Manner) {
    let case = case(what).await;
    case.storage.behave(portal);
    case.drain().await;
    assert_failed(&case, 0);
    let tries = usize::try_from(Limits::default().file_tries).expect("tries");
    assert_eq!(case.asked(), tries, "no more than the tries of a file");
    case.ends_after_the_portal().await;
}

#[test]
fn a_portal_page_is_no_file_in_a_first_download() {
    for what in EVERY {
        on_runtime(first_download(what, HTML));
    }
}

/// With a type that says nothing, the first bytes tell a document and the size an image.
#[test]
fn a_page_with_the_type_of_a_file_is_no_document_and_no_image_of_a_known_size() {
    let vague = Manner::Portal("application/octet-stream");
    for what in [What::Sized, What::Pdf, What::Epub] {
        on_runtime(first_download(what, vague));
    }
}

async fn resumed(what: What, portal: Manner) {
    let case = begun(what).await;
    case.storage.behave(portal);
    case.drain().await;
    assert_failed(&case, 2);
    case.ends_after_the_portal().await;
    assert_eq!(case.storage.asked().last(), Some(&Some(CUT)), "{what:?}");
}

#[test]
fn a_portal_page_in_place_of_the_rest_keeps_the_saved_bytes() {
    for what in EVERY {
        on_runtime(resumed(what, HTML));
        on_runtime(resumed(what, Manner::Portal("application/octet-stream")));
    }
}

#[test]
fn a_portal_fails_the_chapter_as_a_server_error() {
    on_runtime(async {
        let case = case(What::Pdf).await;
        case.storage.behave(HTML);
        case.drain().await;
        assert_eq!(case.rig.state(1), FAILED);
    });
}

fn allowed(kind: FileKind, all: &[&str]) -> usize {
    let each = all.iter().filter(|media| kind.allows(Some(media)));
    each.count()
}

#[test]
fn only_a_type_that_cannot_be_the_file_is_refused() {
    let web = [
        "text/html",
        "Text/HTML; charset=utf-8",
        "application/xhtml+xml",
    ];
    let data = ["text/plain", "application/json", "application/pdf"];
    let vague = [
        "application/octet-stream",
        "binary/octet-stream",
        "",
        "image/svg+xml",
    ];
    let counts = |kind| {
        [
            allowed(kind, &web),
            allowed(kind, &data),
            allowed(kind, &vague),
        ]
    };
    assert_eq!(counts(FileKind::Image), [0, 0, 4]);
    assert_eq!(counts(FileKind::Pdf), [0, 3, 4]);
    assert_eq!(counts(FileKind::Epub), [0, 3, 4]);
}

#[test]
fn an_answer_with_no_type_is_accepted() {
    assert!(FileKind::Image.allows(None) && FileKind::Pdf.allows(None));
}

async fn replaced(edition: Edition) -> Case {
    let case = begun(What::Unsized).await;
    case.storage.replace(edition);
    case.storage.behave(Manner::NoRanges);
    case.drain().await;
    case
}

/// The file of the server is now a small one: its tag says that it is another.
#[test]
fn a_smaller_file_of_another_version_takes_the_place_of_the_saved_bytes() {
    on_runtime(async {
        let small = Edition {
            bytes: vec![9; 5000],
            named: "ETag: \"two\"\r\n".to_owned(),
        };
        let case = replaced(small).await;
        assert_eq!(case.rig.state(1), Some(State::Done));
        let stored = std::fs::read(case.rig.file(1, What::Unsized.file()));
        assert_eq!(stored.expect("the file"), vec![9; 5000]);
    });
}

/// A whole answer that names no version is taken when it is longer than what is saved.
#[test]
fn a_whole_file_with_no_version_counts_when_it_is_longer() {
    on_runtime(async {
        let nameless = |length| Edition {
            bytes: vec![9; length],
            named: String::new(),
        };
        let longer = replaced(nameless(CUT + 1)).await;
        assert_eq!(longer.rig.state(1), Some(State::Done));
        assert_eq!(longer.rig.temporaries(), Vec::<PathBuf>::new());
        let shorter = replaced(nameless(CUT)).await;
        assert_eq!(shorter.rig.state(1), FAILED);
        assert_eq!(shorter.rig.temporaries().len(), 2);
    });
}
