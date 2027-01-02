//! A file whose transfer was cut off goes on from the bytes already saved (`DOWN-G2`, #897), and is
//! never a mix of two versions.
//!
//! The storage is a socket that serves ranges and cuts, holds or spoils its answers where a test
//! says; the api, the client, the disk and the engine are the real ones.

#![cfg(test)]

pub mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gatuno_downloads::{ByteCount, Drained, Failure, RESUMABLE, Request, Selection, State};
use gatuno_testkit::HttpMock;

use common::fakes::Mode;
use common::raw::{Gate, Raw};
use common::rig::{Before, Rig, Setup, images, mount, on_runtime, rig, until};
use common::storage::{Edition, Manner, Storage};
use common::{AKIRA, Users, book, chapter, user};

const MIB: usize = 1024 * 1024;
const SIZE: usize = 2 * MIB + 123;
/// A cut in the middle of the file.
const CUT: usize = MIB + 5;
const PAGE: &str = "pages/0001.webp";
const ONE: &str = "ETag: \"one\"\r\n";
const TWO: &str = "ETag: \"two\"\r\n";

/// Bytes no two places of which look alike, and other ones for another `seed`.
fn noise(seed: u32, length: usize) -> Vec<u8> {
    let next = |state: &u32| Some(state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let states = std::iter::successors(Some(seed), next);
    states
        .map(|state| state.to_be_bytes()[0])
        .take(length)
        .collect()
}

fn edition(seed: u32, named: &str) -> Edition {
    Edition {
        bytes: noise(seed, SIZE),
        named: named.to_owned(),
    }
}

/// Chapter 1 has one page, which the storage serves.
struct Case {
    api: HttpMock,
    raw: Raw,
    storage: Storage,
    rig: Rig,
}

async fn list(api: &HttpMock, url: String, size: Option<u64>) {
    let body = images(1, &book(AKIRA), &[(url, size)]);
    mount(api, 1, &body).await;
}

async fn case_with(edition: Edition, change: impl FnOnce(&mut Setup)) -> Case {
    let api = HttpMock::start().await;
    let raw = Raw::start();
    let storage = Storage::at(&raw, "/p1.webp", edition);
    list(&api, raw.url("/p1.webp"), None).await;
    let mut setup = Setup::on(&api.uri());
    change(&mut setup);
    let rig = rig(setup);
    rig.queue(&[1]).await;
    Case {
        api,
        raw,
        storage,
        rig,
    }
}

async fn case() -> Case {
    case_with(edition(1, ONE), |_| ()).await
}

impl Case {
    async fn drain(&self) {
        assert_eq!(self.rig.drain().await, Ok(Drained::Idle));
    }

    async fn ask(&self, asked: Request) {
        let one = Selection::Chapters(vec![chapter(1)]);
        self.rig
            .downloads
            .apply(asked, &one)
            .await
            .expect("applied");
    }

    /// Whether the file is these bytes: a failure must not print megabytes.
    fn has(&self, bytes: &[u8]) -> bool {
        std::fs::read(self.rig.file(1, PAGE)).expect("the file") == bytes
    }

    fn assert_done(&self, seed: u32) {
        assert_eq!(self.rig.state(1), Some(State::Done));
        assert!(self.has(&noise(seed, SIZE)), "the file is not the version");
        let record = self.rig.downloads.record(&chapter(1)).expect("record");
        let length = record.expect("held").files[0].length;
        assert_eq!(length.map(ByteCount::get), u64::try_from(SIZE).ok());
        assert_eq!(self.rig.temporaries(), Vec::<PathBuf>::new());
    }

    /// Runs the queue until the transfer took the `sent` bytes the answer has before `gate`, then ends
    /// the run, as the time limit of a Worker does.
    async fn stop_at(&self, (gate, sent): (&Gate, usize)) {
        let running = self.rig.start();
        until("the bytes are taken", || self.rig.writing.bytes() == sent).await;
        self.rig.engine.cancel(&self.rig.engine.scope());
        running.await.expect("joined").expect("the run ends");
        gate.open();
    }

    /// The bytes in the temporary file.
    fn saved(&self) -> usize {
        let found = self.rig.temporaries();
        let bytes = found
            .iter()
            .find(|path| path.extension() != Some("json".as_ref()));
        let length = bytes.and_then(|path| std::fs::metadata(path).ok());
        length.map_or(0, |found| usize::try_from(found.len()).expect("length"))
    }

    /// The same device in a new process, with the disk as `change` makes it.
    fn started_again(self, change: impl FnOnce(&mut Setup)) -> Self {
        let mut setup = Setup::on(&self.api.uri());
        setup.before = Some(Before {
            database: self.rig.database,
            library: self.rig.library,
            directory: self.rig.directory,
        });
        change(&mut setup);
        Self {
            rig: rig(setup),
            ..self
        }
    }
}

/// A case whose first run was stopped with the first MiB saved.
async fn stopped() -> Case {
    let case = case().await;
    let gate = case.storage.hold(CUT);
    case.stop_at((&gate, CUT)).await;
    case
}

#[test]
fn a_lost_connection_goes_on_from_the_saved_bytes() {
    on_runtime(async {
        let case = case().await;
        case.storage.cut([CUT]);
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked(), [None, Some(CUT)]);
        let last = case.storage.heads().pop().expect("a request");
        assert!(last.contains("if-range: \"one\"\r\n"), "{last}");
        assert!(last.contains("accept-encoding: identity\r\n"), "{last}");
    });
}

#[test]
fn the_end_of_a_run_keeps_the_bytes_for_the_next_one() {
    on_runtime(async {
        let case = stopped().await;
        assert_eq!(case.saved(), CUT);
        let found = case.rig.temporaries();
        let note = found
            .iter()
            .find(|path| path.extension() == Some("json".as_ref()));
        let note = std::fs::read_to_string(note.expect("the note")).expect("read");
        assert!(!note.contains("p1.webp"), "{note}");
        assert!(!case.rig.file(1, PAGE).exists());
        let record = case.rig.downloads.record(&chapter(1)).expect("record");
        assert_eq!(record.expect("held").files[0].length, None);
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked(), [None, Some(CUT)]);
    });
}

fn large(seed: u32) -> Edition {
    Edition {
        bytes: noise(seed, 6 * MIB),
        named: ONE.to_owned(),
    }
}

/// Overwrites the temporary file from `from` on with zeros, its length kept: what a power cut
/// leaves of bytes that were written and not synced.
fn lose_after(rig: &Rig, from: usize) {
    let found = rig.temporaries();
    let path = found
        .iter()
        .find(|path| path.extension() == Some("part".as_ref()));
    let path = path.expect("the bytes");
    let mut bytes = std::fs::read(path).expect("read");
    assert!(bytes.len() > from, "{}", bytes.len());
    bytes[from..].fill(0);
    std::fs::write(path, bytes).expect("written");
}

/// A killed process notes nothing more: the bytes after the last sync are not used, whatever the
/// length of the file says.
#[test]
fn a_killed_process_goes_on_from_what_was_synced() {
    on_runtime(async {
        let killed = |setup: &mut Setup| setup.fault = Some(Mode::Killed);
        let case = case_with(large(1), killed).await;
        let sent = 5 * MIB + MIB / 2;
        let gate = case.storage.hold(sent);
        case.stop_at((&gate, sent)).await;
        lose_after(&case.rig, 4 * MIB + MIB / 2);
        let case = case.started_again(|_| ());
        case.drain().await;
        assert_eq!(case.rig.state(1), Some(State::Done));
        assert!(case.has(&large(1).bytes));
        let from = case.storage.asked()[1].expect("the rest");
        assert!((4 * MIB..5 * MIB).contains(&from), "{from}");
    });
}

/// Another version of the same length, whose rest would fit the saved bytes.
#[test]
fn a_file_that_changed_is_fetched_whole() {
    on_runtime(async {
        let case = stopped().await;
        case.storage.replace(edition(2, TWO));
        case.drain().await;
        case.assert_done(2);
        assert_eq!(case.storage.asked(), [None, Some(CUT)]);
    });
}

async fn changed_behind(manner: Manner) {
    let case = stopped().await;
    case.storage.replace(edition(2, TWO));
    case.storage.behave(manner);
    case.drain().await;
    case.assert_done(2);
    assert_eq!(case.storage.asked(), [None, Some(CUT), None], "{manner:?}");
}

#[test]
fn a_storage_that_ignores_the_validator_never_gives_a_mix() {
    on_runtime(changed_behind(Manner::IgnoresIfRange));
    on_runtime(changed_behind(Manner::Nameless));
}

async fn answered_with(manner: Manner, asked: &[Option<usize>]) {
    let case = stopped().await;
    case.storage.behave(manner);
    case.drain().await;
    case.assert_done(1);
    assert_eq!(case.storage.asked(), asked, "{manner:?}");
}

#[test]
fn an_answer_that_is_not_the_rest_gives_the_whole_file() {
    on_runtime(answered_with(Manner::NoRanges, &[None, Some(CUT)]));
    let again = [None, Some(CUT), None];
    on_runtime(answered_with(Manner::Shifted, &again));
    on_runtime(answered_with(Manner::OtherTotal, &again));
    on_runtime(answered_with(Manner::Compressed, &again));
    on_runtime(answered_with(Manner::Refuses, &again));
}

/// Two errors in a row, and the whole file is asked for, so the chapter ends all the same.
#[test]
fn a_storage_that_fails_every_range_does_not_hold_the_chapter_for_ever() {
    let asked = [None, Some(CUT), Some(CUT), None];
    on_runtime(answered_with(Manner::Fails, &asked));
}

/// A host that takes a request for a range and never answers it. Nothing says that it is not the
/// connection, so the bytes stay.
#[test]
fn a_storage_that_hangs_on_every_range_fails_the_chapter_and_keeps_the_bytes() {
    on_runtime(async {
        let hurried = |setup: &mut Setup| setup.limits.file_receive = Duration::from_millis(300);
        let case = stopped().await.started_again(hurried);
        case.storage.behave(Manner::Hangs);
        case.fails_with_the_bytes(CUT).await;
        assert_eq!(
            case.storage.asked(),
            [None, Some(CUT), Some(CUT), Some(CUT)]
        );
    });
}

const RIDE: usize = 5 * MIB;

/// A file of which 5 MiB are saved.
async fn far() -> Case {
    let case = case_with(large(1), |_| ()).await;
    let gate = case.storage.hold(RIDE);
    case.stop_at((&gate, RIDE)).await;
    assert_eq!(case.saved(), RIDE);
    case
}

impl Case {
    /// The run ends with the chapter failed and so many bytes saved, from which a retry goes on.
    async fn fails_with_the_bytes(&self, saved: usize) {
        self.drain().await;
        assert!(matches!(self.rig.state(1), Some(State::Failed(_))));
        assert_eq!(self.rig.temporaries().len(), 2);
        assert_eq!(self.saved(), saved);
    }

    async fn ends_from(&self, saved: usize) {
        self.storage.mend();
        self.ask(Request::Retry).await;
        self.drain().await;
        assert_eq!(self.rig.state(1), Some(State::Done));
        assert!(self.has(&large(1).bytes));
        assert_eq!(self.storage.asked().last(), Some(&Some(saved)));
        assert_eq!(self.rig.temporaries(), Vec::<PathBuf>::new());
    }
}

/// The answers of a train: two that are cut before any byte, and one that is cut soon after.
#[test]
fn a_connection_that_keeps_breaking_never_costs_the_saved_bytes() {
    on_runtime(async {
        let case = far().await;
        case.storage.cut([0, 0, 100_000]);
        case.fails_with_the_bytes(RIDE + 100_000).await;
        let rest = Some(RIDE);
        assert_eq!(case.storage.asked(), [None, rest, rest, rest]);
        case.ends_from(RIDE + 100_000).await;
    });
}

#[test]
fn one_answer_with_no_bytes_after_a_short_one_does_not_ask_for_the_whole_file() {
    on_runtime(async {
        let case = far().await;
        case.storage.cut([300_000, 0, 0]);
        case.fails_with_the_bytes(RIDE + 300_000).await;
        assert!(case.storage.asked()[1..].iter().all(Option::is_some));
        case.ends_from(RIDE + 300_000).await;
    });
}

/// A server that wants no request says nothing of ranges, and its refusals are no tries: there are
/// three, and the file ends.
#[test]
fn a_busy_server_is_never_asked_for_the_whole_file() {
    on_runtime(async {
        let case = far().await;
        let turns = [Manner::Busy, Manner::Busy, Manner::Busy, Manner::Standard];
        case.storage.behave_in_turn(turns);
        case.drain().await;
        assert!(case.has(&large(1).bytes));
        let rest = Some(RIDE);
        assert_eq!(case.storage.asked(), [None, rest, rest, rest, rest]);
    });
}

/// The rest between two errors: the server does serve ranges.
#[test]
fn errors_that_are_not_in_a_row_do_not_ask_for_the_whole_file() {
    on_runtime(async {
        let case = far().await;
        let turns = [Manner::Fails, Manner::Standard, Manner::Fails];
        case.storage.behave_in_turn(turns);
        case.storage.cut([0, 0, 0]);
        case.fails_with_the_bytes(RIDE).await;
        assert!(case.storage.asked()[1..].iter().all(Option::is_some));
    });
}

/// The same with a rest that brings enough for new tries: the error before it is forgotten.
#[test]
fn a_rest_that_was_served_sets_the_count_of_errors_back() {
    on_runtime(async {
        let case = case_with(large(1), |_| ()).await;
        let fails = Manner::Fails;
        let turns = [Manner::Standard, fails, Manner::Standard, fails];
        case.storage
            .behave_in_turn(turns.into_iter().chain([Manner::Standard]));
        case.storage.cut([CUT, 0, 2 * MIB, 0]);
        case.drain().await;
        assert!(case.has(&large(1).bytes));
        let far = Some(CUT + 2 * MIB);
        let asked = [None, Some(CUT), Some(CUT), far, far];
        assert_eq!(case.storage.asked(), asked);
    });
}

/// Two errors that passed, and then the whole file cut short of what is saved.
#[test]
fn a_whole_file_that_is_cut_early_leaves_the_saved_bytes() {
    on_runtime(async {
        let case = far().await;
        let turns = [Manner::Fails, Manner::Fails, Manner::Standard];
        case.storage.behave_in_turn(turns);
        case.storage.cut([0, 0, 4 * MIB + 300_000]);
        case.fails_with_the_bytes(RIDE).await;
        assert_eq!(case.storage.asked(), [None, Some(RIDE), Some(RIDE), None]);
        case.ends_from(RIDE).await;
    });
}

/// The new file takes the place of the saved one as soon as it is longer.
#[test]
fn a_whole_file_that_is_cut_late_is_gone_on_from() {
    on_runtime(async {
        let case = far().await;
        let turns = [Manner::Fails, Manner::Fails, Manner::Standard];
        case.storage.behave_in_turn(turns);
        case.storage.cut([0, 0, RIDE + 200_000]);
        case.fails_with_the_bytes(RIDE + 200_000).await;
        assert_eq!(case.storage.asked()[3], None);
        case.ends_from(RIDE + 200_000).await;
    });
}

/// Both files are on the disk for a while: with no room for the second the first one stays.
#[test]
fn a_whole_file_with_no_room_beside_the_saved_bytes_leaves_them() {
    on_runtime(async {
        let size = u64::try_from(6 * MIB).expect("size");
        let tight = far().await.started_again(|setup| roomy(setup, size));
        tight.storage.behave(Manner::Fails);
        tight.fails_with_the_bytes(RIDE).await;
        assert_eq!(
            tight.rig.state(1),
            Some(State::Failed(Failure::StorageFull))
        );
        let case = tight.started_again(|setup| roomy(setup, size + 1));
        case.ask(Request::Retry).await;
        case.drain().await;
        assert!(case.has(&large(1).bytes));
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
    });
}

/// An error page that hides another version: the saved bytes are of no use any more.
#[test]
fn a_whole_file_of_another_version_is_written_in_place_of_the_saved_bytes() {
    on_runtime(async {
        let case = stopped().await;
        case.storage.replace(edition(2, TWO));
        case.storage.behave(Manner::Fails);
        case.storage.cut([0, 0, 100_000]);
        case.fails_with_the_bytes(100_000).await;
    });
}

#[test]
fn a_delete_while_the_whole_file_is_written_beside_leaves_neither() {
    on_runtime(async {
        let case = far().await;
        case.storage.behave(Manner::Fails);
        case.storage.cut([0, 0]);
        let gate = case.storage.hold(MIB);
        let _running = case.rig.start();
        let two = || gate.reached() && case.rig.temporaries().len() == 3;
        until("both files are there", two).await;
        case.ask(Request::Delete).await;
        case.rig.engine.cancel_and_wait().await;
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
        gate.open();
    });
}

async fn starts_again(edition: Edition) {
    let bytes = edition.bytes.clone();
    let case = case_with(edition, |_| ()).await;
    case.storage.cut([bytes.len().saturating_sub(1)]);
    case.drain().await;
    assert_eq!(case.rig.state(1), Some(State::Done));
    assert!(case.has(&bytes));
    assert_eq!(case.storage.asked(), [None, None]);
}

#[test]
fn a_file_nothing_names_the_version_of_starts_again() {
    let unnamed = [
        "",
        "ETag: W/\"one\"\r\n",
        "ETag: W/\"one\"\r\nLast-Modified: Mon, 02 Nov 2026 10:00:00 GMT\r\n",
        // Later than the answer: a clock that is wrong says nothing.
        "Last-Modified: Wed, 02 Dec 2026 10:00:00 GMT\r\n",
        // The second it was answered in: it may change once more in it.
        "Last-Modified: Tue, 01 Dec 2026 10:00:00 GMT\r\n",
        "ETag: \"one\"\r\nContent-Encoding: gzip\r\n",
    ];
    for named in unnamed {
        on_runtime(starts_again(edition(1, named)));
    }
}

#[test]
fn a_date_names_a_version_when_there_is_no_tag() {
    on_runtime(async {
        let dated = "Last-Modified: Mon, 02 Nov 2026 10:00:00 GMT\r\n";
        let case = case_with(edition(1, dated), |_| ()).await;
        case.storage.cut([CUT]);
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked(), [None, Some(CUT)]);
    });
}

#[test]
fn a_file_below_the_size_starts_again_and_leaves_nothing() {
    let below = usize::try_from(RESUMABLE.get()).expect("size") - 1;
    let small = Edition {
        bytes: noise(1, below),
        named: ONE.to_owned(),
    };
    on_runtime(starts_again(small.clone()));
    on_runtime(async {
        let case = case_with(small, |_| ()).await;
        case.storage.cut([500_000, 500_000, 500_000]);
        case.drain().await;
        assert_eq!(case.rig.state(1), Some(State::Failed(Failure::TimedOut)));
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
    });
}

#[test]
fn a_server_that_cuts_every_answer_after_a_few_bytes_gets_three_tries() {
    on_runtime(async {
        let case = case().await;
        case.storage.cut([100_000; 9]);
        case.drain().await;
        assert_eq!(case.rig.state(1), Some(State::Failed(Failure::TimedOut)));
        assert_eq!(case.storage.asked(), [None, Some(100_000), Some(200_000)]);
        // What was saved stays for the retry of the user.
        case.storage.mend();
        case.ask(Request::Retry).await;
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked().last(), Some(&Some(300_000)));
    });
}

#[test]
fn a_try_that_brings_a_good_part_of_the_file_is_not_counted() {
    on_runtime(async {
        let case = case_with(large(1), |_| ()).await;
        case.storage.cut([MIB; 5]);
        case.drain().await;
        assert_eq!(case.rig.state(1), Some(State::Done));
        let asked = [None, Some(MIB), Some(2 * MIB), Some(3 * MIB)];
        assert_eq!(case.storage.asked()[..4], asked);
        assert_eq!(case.storage.asked().len(), 6);
        assert!(case.has(&noise(1, 6 * MIB)));
    });
}

#[test]
fn a_delete_takes_the_saved_bytes() {
    on_runtime(async {
        let case = stopped().await;
        case.ask(Request::Pause).await;
        assert_eq!(case.saved(), CUT);
        case.ask(Request::Delete).await;
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
        case.rig.queue(&[1]).await;
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked(), [None, None]);
    });
}

#[test]
fn a_delete_in_the_middle_of_a_file_leaves_no_bytes() {
    on_runtime(async {
        let case = case().await;
        let gate = case.storage.hold(CUT);
        let _running = case.rig.start();
        until("mid-file", || gate.reached() && case.saved() > 0).await;
        case.ask(Request::Delete).await;
        case.rig.engine.cancel_and_wait().await;
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
        assert!(!case.rig.has_directory(1));
        gate.open();
    });
}

/// A pause and a resume at once: the transfer that goes on waits for the one that was stopped.
#[test]
fn a_pause_in_the_middle_of_a_file_and_a_resume_go_on() {
    on_runtime(async {
        let case = case().await;
        let gate = case.storage.hold(CUT);
        let _running = case.rig.start();
        until("mid-file", || gate.reached() && case.saved() > 0).await;
        case.ask(Request::Pause).await;
        case.ask(Request::Resume).await;
        until("done", || case.rig.is(1, State::Done)).await;
        case.assert_done(1);
        assert_eq!(case.storage.asked().len(), 2);
        gate.open();
    });
}

#[test]
fn a_chapter_replaced_on_the_server_starts_again_from_its_new_address() {
    on_runtime(async {
        let case = stopped().await;
        let other = Storage::at(&case.raw, "/p2.webp", edition(2, ONE));
        case.api.reset().await.expect("reset");
        list(&case.api, case.raw.url("/p2.webp"), None).await;
        let reach = common::fakes::Switch::new(gatuno_downloads::Link::Reachable);
        let case = case.started_again(|setup| setup.reach = Some(reach));
        case.drain().await;
        case.assert_done(2);
        assert_eq!(other.asked(), [None]);
    });
}

#[test]
fn a_manifest_with_another_size_starts_again() {
    on_runtime(async {
        let case = stopped().await;
        let bytes = noise(2, SIZE + 1);
        case.storage.replace(Edition {
            bytes: bytes.clone(),
            named: ONE.to_owned(),
        });
        case.api.reset().await.expect("reset");
        let size = u64::try_from(SIZE + 1).ok();
        list(&case.api, case.raw.url("/p1.webp"), size).await;
        let reach = common::fakes::Switch::new(gatuno_downloads::Link::Reachable);
        let case = case.started_again(|setup| setup.reach = Some(reach));
        case.drain().await;
        assert!(case.has(&bytes));
        assert_eq!(case.storage.asked(), [None, None]);
    });
}

#[test]
fn the_rest_is_asked_for_through_a_redirect_with_no_credentials() {
    on_runtime(async {
        let case = case().await;
        let moved = format!(
            "HTTP/1.1 302 Found\r\nLocation: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            case.raw.url("/p1.webp")
        );
        let moved = vec![common::raw::Step::Send(moved.into_bytes())];
        case.raw.serve("/moved.webp", vec![moved]);
        case.api.reset().await.expect("reset");
        list(&case.api, case.raw.url("/moved.webp"), None).await;
        let reach = common::fakes::Switch::new(gatuno_downloads::Link::Reachable);
        let case = case.started_again(|setup| setup.reach = Some(reach));
        case.storage.cut([CUT]);
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked(), [None, Some(CUT)]);
        let heads = case.storage.heads().concat();
        let named = ["authorization:", "cookie:", "x-device-id:"];
        assert!(!named.iter().any(|name| heads.contains(name)), "{heads}");
    });
}

/// A disk with so much free, of which one byte must stay.
const fn roomy(setup: &mut Setup, free: u64) {
    setup.fault = Some(Mode::Free(ByteCount::new(free)));
    setup.limits.min_free = ByteCount::new(1);
}

/// The bytes saved are on the disk already: only the rest has to fit.
#[test]
fn the_free_space_counts_only_the_bytes_that_are_missing() {
    on_runtime(async {
        let missing = u64::try_from(SIZE - CUT).expect("size");
        let case = stopped().await.started_again(|setup| roomy(setup, missing));
        case.drain().await;
        assert_eq!(case.rig.state(1), Some(State::Failed(Failure::StorageFull)));
        assert_eq!(case.saved(), CUT);
        let case = case.started_again(|setup| roomy(setup, missing + 1));
        case.ask(Request::Retry).await;
        case.drain().await;
        case.assert_done(1);
    });
}

#[test]
fn a_disk_that_is_full_keeps_nothing() {
    on_runtime(async {
        let full = |setup: &mut Setup| setup.fault = Some(Mode::FullAfter(CUT));
        let case = case_with(edition(1, ONE), full).await;
        case.drain().await;
        assert_eq!(case.rig.state(1), Some(State::Failed(Failure::StorageFull)));
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
    });
}

/// User 1 is stopped in the middle of the file; user 2 queues the same chapter.
async fn shared() -> (Case, Arc<Users>) {
    let users = Users::guest();
    users.sign_in(&user('1'));
    let own = Arc::clone(&users);
    let case = case_with(edition(1, ONE), |setup| setup.users = Some(own)).await;
    let gate = case.storage.hold(CUT);
    case.stop_at((&gate, CUT)).await;
    users.sign_in(&user('2'));
    case.rig.queue(&[1]).await;
    (case, users)
}

#[test]
fn a_second_user_goes_on_from_the_bytes_of_the_first() {
    on_runtime(async {
        let (case, users) = shared().await;
        case.drain().await;
        case.assert_done(1);
        assert_eq!(case.storage.asked(), [None, Some(CUT)]);
        users.sign_in(&user('1'));
        assert_ne!(case.rig.state(1), Some(State::Done));
    });
}

#[test]
fn the_saved_bytes_go_with_the_last_user_who_has_the_chapter() {
    on_runtime(async {
        let (case, users) = shared().await;
        case.ask(Request::Delete).await;
        assert_eq!(case.saved(), CUT);
        case.rig.downloads.reconcile().expect("reconcile");
        assert_eq!(case.saved(), CUT);
        users.sign_in(&user('1'));
        case.ask(Request::Delete).await;
        assert_eq!(case.rig.temporaries(), Vec::<PathBuf>::new());
    });
}

/// The session changes in the middle of a file, and the first user comes back later.
#[test]
fn a_sign_out_keeps_the_bytes_for_the_same_user() {
    on_runtime(async {
        let users = Users::guest();
        users.sign_in(&user('1'));
        let own = Arc::clone(&users);
        let case = case_with(edition(1, ONE), |setup| setup.users = Some(own)).await;
        let gate = case.storage.hold(CUT);
        let running = case.rig.start();
        until("mid-file", || gate.reached() && case.saved() > 0).await;
        users.sign_out();
        running.await.expect("joined").expect("the run ends");
        gate.open();
        case.drain().await;
        assert_eq!(case.storage.asked().len(), 1);
        users.sign_in(&user('1'));
        case.drain().await;
        case.assert_done(1);
        assert!(case.storage.asked()[1].is_some());
    });
}
