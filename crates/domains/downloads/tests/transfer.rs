//! A file is written under a temporary name and renamed when its length is right: the checks of
//! the length with and without `Content-Length`, the tries, the full disk (`DOWN-C8`, `DOWN-C12`).
//!
//! The server is `gatuno-http` against a socket that sends the bytes a test gives it, so a body
//! can stop short or have no end. Nothing is decoded: the bytes stored are the bytes sent.

#![cfg(test)]

pub mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gatuno_core::ServerAddress;
use gatuno_downloads::{
    Asked, ByteCount, DiskSink, Failure, HttpNetwork, MIN_FREE, Network, Sink, State,
};
use gatuno_http::{Config, Http};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, signed_in_session};

use common::fakes::Mode;
use common::raw::{self, Gate, Raw, Step};
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, route, temporaries_in, until};
use common::{AKIRA, book, chapter};

const GZIP: &[u8] = &[0x1f, 0x8b, 0x08, 0x00, 0x01, 0x02];
const PAGE: &str = "pages/0001.webp";
const HUNDRED_MB: usize = 104_857_600;
const HUNDRED: u64 = 104_857_600;

/// The mock server of the api, the socket of the files, and the transfer: chapter 1 has one page
/// at `/p1` of the socket, with the size the manifest states for it.
struct Case {
    raw: Raw,
    rig: Rig,
    _api: HttpMock,
}

/// What a test changes about the setup.
#[derive(Debug, Clone, Copy)]
enum Tweak {
    Plain,
    Fault(Mode),
    Roomy(ByteCount),
    Reserve,
    /// How long the server may stay silent in the middle of a file.
    Silence(Duration),
}

fn tweaked(mut setup: Setup, tweak: Tweak) -> Setup {
    match tweak {
        Tweak::Plain => {}
        Tweak::Fault(mode) => setup.fault = Some(mode),
        Tweak::Roomy(free) => {
            setup.fault = Some(Mode::Free(free));
            setup.limits.min_free = MIN_FREE;
        }
        Tweak::Reserve => setup.limits.min_free = MIN_FREE,
        Tweak::Silence(longest) => setup.limits.file_receive = longest,
    }
    setup
}

async fn case_with(answers: Vec<Vec<Step>>, size: Option<u64>, tweak: Tweak) -> Case {
    let api = HttpMock::start().await;
    let raw = Raw::start();
    raw.serve("/p1.webp", answers);
    let pages = [(raw.url("/p1.webp"), size)];
    mount(&api, 1, &images(1, &book(AKIRA), &pages)).await;
    let setup = tweaked(Setup::on(&api.uri()), tweak);
    Case {
        rig: rig(setup),
        raw,
        _api: api,
    }
}

async fn case(answers: Vec<Vec<Step>>, size: Option<u64>) -> Case {
    case_with(answers, size, Tweak::Plain).await
}

async fn done_or_failed(case: &Case) -> State {
    case.rig.queue(&[1]).await;
    let _engine = case.rig.start();
    until("the chapter ends", || case.rig.ended(1)).await;
    case.rig.state(1).expect("a state")
}

/// Waits until no temporary file is left: the sweep comes after the state that ends the chapter.
async fn swept(case: &Case) {
    until("no temporary file is left", || {
        case.rig.temporaries().is_empty()
    })
    .await;
}

fn stored(case: &Case) -> Vec<u8> {
    std::fs::read(case.rig.file(1, PAGE)).expect("the file")
}

/// Reads the whole file at `url` as a signed-in user of `server`.
async fn read_as_user(server: &str, url: &str) {
    let address = ServerAddress::new(server).expect("address");
    let session = signed_in_session(address.origin()).expect("session");
    let config = Config::new(session, Some(address), "device-1");
    let network = HttpNetwork::new(Arc::new(Http::build(config).expect("client")));
    let opened = network
        .open(Asked { url, saved: None }, Duration::from_secs(3))
        .await;
    let mut body = opened.expect("opened").body;
    assert_eq!(body.next().await, Ok(Some(b"page".to_vec())));
}

#[test]
fn a_file_is_fetched_without_the_session_on_every_hop() {
    on_runtime(async {
        let (api, other) = (HttpMock::start().await, HttpMock::start().await);
        let page = ResponseTemplate::new(200).set_body_bytes(b"page".to_vec());
        let moved = |target: String| ResponseTemplate::new(302).insert_header("location", target);
        let (second, last) = (format!("{}/b", other.uri()), format!("{}/c", api.uri()));
        route(&api, "/a", moved(second)).await;
        route(&other, "/b", moved(last)).await;
        route(&api, "/c", page).await;
        read_as_user(&api.uri(), "/a").await;
        let mut seen = api.requests_without_probe().await;
        seen.extend(other.requests_without_probe().await);
        assert_eq!(seen.len(), 3);
        let named = ["authorization", "cookie", "x-device-id"];
        let carried = seen
            .iter()
            .flat_map(|each| named.map(|name| each.headers.get(name)));
        assert_eq!(carried.flatten().count(), 0);
    });
}

#[test]
fn a_response_with_a_length_is_stored_whole_and_its_length_is_kept() {
    on_runtime(async {
        let case = case(vec![raw::whole(b"0123456789")], Some(10)).await;
        assert_eq!(done_or_failed(&case).await, State::Done);
        assert_eq!(stored(&case), b"0123456789");
        let record = case.rig.downloads.record(&chapter(1)).expect("record");
        let lengths: Vec<_> = record
            .expect("record")
            .files
            .iter()
            .map(|file| file.length)
            .collect();
        assert_eq!(lengths, vec![Some(ByteCount::new(10))]);
        assert_eq!(case.rig.temporaries(), Vec::<std::path::PathBuf>::new());
    });
}

#[test]
fn a_response_shorter_than_its_length_is_a_failed_try_and_leaves_no_file() {
    on_runtime(async {
        let case = case(vec![raw::declared(10, "", b"abcd")], None).await;
        assert_eq!(
            done_or_failed(&case).await,
            State::Failed(Failure::TimedOut)
        );
        assert_eq!(case.raw.hits("/p1.webp"), 3);
        assert!(!case.rig.file(1, PAGE).exists());
        swept(&case).await;
    });
}

#[test]
fn a_chunked_response_that_ends_cleanly_is_accepted() {
    on_runtime(async {
        let case = case(vec![raw::chunked(b"hello")], None).await;
        assert_eq!(done_or_failed(&case).await, State::Done);
        assert_eq!(stored(&case), b"hello");
        assert_eq!(case.raw.hits("/p1.webp"), 1);
    });
}

#[test]
fn a_chunked_response_cut_before_its_end_is_a_failed_try() {
    on_runtime(async {
        let case = case(vec![raw::chunked_cut(b"hello")], None).await;
        assert_eq!(
            done_or_failed(&case).await,
            State::Failed(Failure::TimedOut)
        );
        assert_eq!(case.raw.hits("/p1.webp"), 3);
        assert!(!case.rig.file(1, PAGE).exists());
        swept(&case).await;
    });
}

#[test]
fn a_content_encoding_changes_nothing_when_the_length_is_the_length_sent() {
    on_runtime(async {
        let answers = vec![raw::declared(6, "Content-Encoding: gzip\r\n", GZIP)];
        let case = case(answers, Some(6)).await;
        assert_eq!(done_or_failed(&case).await, State::Done);
        assert_eq!(stored(&case), GZIP);
        let on_disk = std::fs::metadata(case.rig.file(1, PAGE))
            .expect("metadata")
            .len();
        assert_eq!(on_disk, 6);
    });
}

#[test]
fn a_content_encoding_response_cut_short_of_its_length_is_a_failed_try() {
    on_runtime(async {
        let answers = vec![raw::declared(10, "Content-Encoding: gzip\r\n", GZIP)];
        let case = case(answers, None).await;
        assert_eq!(
            done_or_failed(&case).await,
            State::Failed(Failure::TimedOut)
        );
        assert_eq!(case.raw.hits("/p1.webp"), 3);
        assert!(!case.rig.file(1, PAGE).exists());
    });
}

#[test]
fn a_clean_body_that_differs_from_the_size_of_the_manifest_is_a_failed_try() {
    on_runtime(async {
        let case = case(vec![raw::chunked(b"hello")], Some(8)).await;
        assert_eq!(done_or_failed(&case).await, State::Failed(Failure::Unknown));
        assert_eq!(case.raw.hits("/p1.webp"), 3);
        assert!(!case.rig.file(1, PAGE).exists());
        swept(&case).await;
    });
}

#[test]
fn a_body_that_equals_the_size_of_the_manifest_is_accepted() {
    on_runtime(async {
        let case = case(vec![raw::chunked(b"hello")], Some(5)).await;
        assert_eq!(done_or_failed(&case).await, State::Done);
    });
}

#[test]
fn a_file_gets_three_tries_in_all_and_a_later_one_can_succeed() {
    on_runtime(async {
        let answers = vec![raw::status(500), raw::status(503), raw::whole(b"ok")];
        let case = case(answers, None).await;
        assert_eq!(done_or_failed(&case).await, State::Done);
        assert_eq!(case.raw.hits("/p1.webp"), 3);
    });
}

#[test]
fn a_file_that_fails_every_try_fails_the_chapter_with_the_server_error() {
    on_runtime(async {
        let case = case(vec![raw::status(500)], None).await;
        assert_eq!(done_or_failed(&case).await, State::Failed(Failure::Server));
        assert_eq!(case.raw.hits("/p1.webp"), 3);
    });
}

/// A body of one byte after each gate, with the gates.
fn dripped(count: usize) -> (Vec<Step>, Vec<Arc<Gate>>) {
    let gates: Vec<_> = (0..count).map(|_| Gate::new()).collect();
    let drips = gates
        .iter()
        .flat_map(|gate| [Step::Wait(Arc::clone(gate)), Step::Send(b"x".to_vec())]);
    let head = Step::Send(raw::head(count, ""));
    (std::iter::once(head).chain(drips).collect(), gates)
}

/// Opens each gate a moment after the server reached it.
async fn opened_slowly(gates: &[Arc<Gate>]) {
    for gate in gates {
        until("the server paused", || gate.reached()).await;
        tokio::time::sleep(Duration::from_millis(700)).await;
        gate.open();
    }
}

/// v0.4.1 gave a file nine minutes; here only a silence of the server ends a try (`DOWN-G2`).
#[test]
fn a_file_that_takes_longer_than_the_silence_allowed_is_not_failed_while_it_goes_on() {
    on_runtime(async {
        let silence = Duration::from_secs(2);
        let (answer, gates) = dripped(4);
        let case = case_with(vec![answer], None, Tweak::Silence(silence)).await;
        case.rig.queue(&[1]).await;
        let _engine = case.rig.start();
        let from = std::time::Instant::now();
        opened_slowly(&gates).await;
        until("the chapter ends", || case.rig.ended(1)).await;
        assert!(from.elapsed() > silence);
        assert_eq!(case.rig.state(1), Some(State::Done));
        assert_eq!(case.raw.hits("/p1.webp"), 1);
    });
}

#[test]
fn a_file_on_which_the_server_goes_silent_fails_as_timed_out_after_its_tries() {
    on_runtime(async {
        let gate = Gate::new();
        let answer = raw::paused(b"0123", b"4567", &gate);
        let silence = Tweak::Silence(Duration::from_millis(300));
        let case = case_with(vec![answer], None, silence).await;
        let ended = done_or_failed(&case).await;
        gate.open();
        assert_eq!(ended, State::Failed(Failure::TimedOut));
        assert_eq!(case.raw.hits("/p1.webp"), 3);
        swept(&case).await;
    });
}

#[test]
fn a_file_the_server_does_not_have_is_not_tried_again() {
    on_runtime(async {
        let case = case(vec![raw::status(404)], None).await;
        assert_eq!(
            done_or_failed(&case).await,
            State::Failed(Failure::NotFound)
        );
        assert_eq!(case.raw.hits("/p1.webp"), 1);
    });
}

#[test]
fn a_file_has_its_temporary_name_until_it_is_whole() {
    on_runtime(async {
        let gate = Gate::new();
        let case = case(vec![raw::paused(b"0123", b"4567", &gate)], None).await;
        case.rig.queue(&[1]).await;
        let _engine = case.rig.start();
        until("the file is being written", || case.rig.is_writing()).await;
        until("the server paused", || gate.reached()).await;
        assert!(!case.rig.file(1, PAGE).exists());
        gate.open();
        until("the chapter is done", || case.rig.is(1, State::Done)).await;
        assert_eq!(stored(&case), b"01234567");
        swept(&case).await;
    });
}

async fn appears_in(root: &Path) {
    while temporaries_in(root).is_empty() {
        tokio::task::yield_now().await;
    }
}

/// Opens a file and drops the opening as soon as the file is in the directory.
async fn stopped_while_opening(sink: &DiskSink, root: &Path) {
    let ident = chapter(1);
    tokio::select! {
        biased;
        () = appears_in(root) => {}
        opened = sink.create(&ident, None) => drop(opened.expect("a file")),
    }
    until("the file is gone", || temporaries_in(root).is_empty()).await;
}

async fn stopped_many_times() {
    let directory = tempfile::tempdir().expect("directory");
    let sink = DiskSink::new(directory.path().to_path_buf());
    for _ in 0..200 {
        stopped_while_opening(&sink, directory.path()).await;
    }
}

/// Many times, since the stop must fall between the making of the file and its hand-over.
#[test]
fn a_transfer_stopped_while_its_file_is_opened_leaves_no_file() {
    on_runtime(stopped_many_times());
}

#[test]
fn a_write_that_runs_out_of_space_deletes_the_file_and_is_not_tried_again() {
    on_runtime(async {
        let answers = vec![raw::whole(b"0123456789")];
        let case = case_with(answers, None, Tweak::Fault(Mode::FullAfter(4))).await;
        assert_eq!(
            done_or_failed(&case).await,
            State::Failed(Failure::StorageFull)
        );
        assert_eq!(case.raw.hits("/p1.webp"), 1);
        assert!(!case.rig.file(1, PAGE).exists());
        swept(&case).await;
    });
}

#[test]
fn a_file_that_would_leave_less_than_200_mb_free_fails_with_storage_full() {
    on_runtime(async {
        let big = raw::declared(HUNDRED_MB, "", b"");
        let short = ByteCount::new(MIN_FREE.get().saturating_add(HUNDRED).saturating_sub(1));
        let case = case_with(vec![big], None, Tweak::Roomy(short)).await;
        assert_eq!(
            done_or_failed(&case).await,
            State::Failed(Failure::StorageFull)
        );
        assert_eq!(case.raw.hits("/p1.webp"), 1);
    });
}

#[test]
fn a_file_that_leaves_the_free_space_is_written() {
    on_runtime(async {
        let case = case_with(vec![raw::whole(b"ok")], None, Tweak::Reserve).await;
        assert_eq!(done_or_failed(&case).await, State::Done);
    });
}

#[test]
fn a_manifest_that_is_not_there_fails_the_chapter_as_not_found() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let target = format!("/chapters/{}", chapter(7).as_str());
        route(&api, &target, ResponseTemplate::new(404)).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[7]).await;
        let _engine = rig.start();
        until("the chapter fails", || rig.ended(7)).await;
        assert_eq!(rig.state(7), Some(State::Failed(Failure::NotFound)));
    });
}
