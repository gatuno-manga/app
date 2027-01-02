//! The queue run by the engine: manifests planned four at a time and retried, planning that
//! waits for the server, pause, resume and delete in the middle of a file, the counts and the
//! pin of the cover, and a transfer that is cancelled or killed.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::time::Duration;

use gatuno_downloads::{
    AlreadyRunning, ByteCount, Failure, Limits, Link, Queued, Request, Selection, State, Totals,
    Waiting,
};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};

use common::fakes::{Counting, Mode, Panicking, Switch};
use common::raw::{self, Gate, Raw};
use common::rig::{
    Before, Rig, Setup, images, mount, on_runtime, rig, route, temporaries_in, until,
};
use common::{AKIRA, BERSERK, book, chapter};

const PAGE: &str = "pages/0001.webp";
const SECOND: &str = "pages/0002.webp";
const AWHILE: Duration = Duration::from_millis(250);

/// A chapter of two pages on the socket, mounted on the api.
async fn mount_two(api: &HttpMock, raw: &Raw, (number, book_id): (u32, &str)) {
    let pages = [
        (raw.url(&format!("/{number}-1.webp")), None),
        (raw.url(&format!("/{number}-2.webp")), None),
    ];
    mount(api, number, &images(number, &book(book_id), &pages)).await;
}

async fn fixture() -> (HttpMock, Raw) {
    (HttpMock::start().await, Raw::start())
}

fn manifest_path() -> String {
    format!("/chapters/{}", chapter(1).as_str())
}

/// Answers the manifest of chapter 1 with `status` for the next `times` requests.
/// The wait it names is too long for the client, so a 429 reaches the engine at once (#944).
async fn manifest_mock(api: &HttpMock, status: u16, times: u64) {
    Mock::given(method("GET"))
        .and(path(manifest_path()))
        .respond_with(ResponseTemplate::new(status).insert_header("retry-after-long", "60"))
        .up_to_n_times(times)
        .mount(api.server())
        .await;
}

async fn manifest_requests(api: &HttpMock) -> usize {
    api.request_count(&manifest_path()).await
}

async fn ends(rig: &Rig) -> State {
    rig.queue(&[1]).await;
    let _engine = rig.start();
    until("the chapter ends", || rig.ended(1)).await;
    rig.state(1).expect("a state")
}

#[test]
fn a_manifest_is_tried_again_up_to_three_times_on_a_busy_server() {
    on_runtime(async {
        let (api, raw) = fixture().await;
        raw.serve("/1-1.webp", vec![raw::whole(b"a")]);
        manifest_mock(&api, 503, 3).await;
        let pages = [(raw.url("/1-1.webp"), None)];
        mount(&api, 1, &images(1, &book(AKIRA), &pages)).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(ends(&rig).await, State::Done);
        assert_eq!(manifest_requests(&api).await, 4);
    });
}

async fn stays_busy(status: u16) {
    let api = HttpMock::start().await;
    manifest_mock(&api, status, 100).await;
    let rig = rig(Setup::on(&api.uri()));
    assert_eq!(
        ends(&rig).await,
        State::Failed(Failure::Server),
        "status {status}"
    );
    assert_eq!(manifest_requests(&api).await, 4, "status {status}");
}

#[test]
fn a_manifest_that_stays_busy_fails_the_chapter_after_its_retries() {
    for status in [429_u16, 502, 503, 504] {
        on_runtime(stays_busy(status));
    }
}

#[test]
fn a_manifest_that_fails_another_way_is_not_tried_again() {
    on_runtime(async {
        let api = HttpMock::start().await;
        manifest_mock(&api, 500, 100).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(ends(&rig).await, State::Failed(Failure::Server));
        assert_eq!(manifest_requests(&api).await, 1);
    });
}

#[test]
fn a_chapter_the_account_may_not_open_waits_for_the_user_to_try_again() {
    on_runtime(async {
        let (api, raw) = fixture().await;
        raw.serve("/1-1.webp", vec![raw::whole(b"a")]);
        manifest_mock(&api, 403, 1).await;
        let pages = [(raw.url("/1-1.webp"), None)];
        mount(&api, 1, &images(1, &book(AKIRA), &pages)).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        rig.drain().await.expect("a run");
        assert_eq!(rig.state(1), Some(State::Failed(Failure::NoAccess)));
        // The access is back, and a second run does not find out by itself.
        rig.drain().await.expect("a second run");
        assert_eq!(rig.state(1), Some(State::Failed(Failure::NoAccess)));
        assert_eq!(manifest_requests(&api).await, 1);
        let selection = Selection::Chapters(vec![chapter(1)]);
        let asked = rig.downloads.apply(Request::Retry, &selection).await;
        asked.expect("try again");
        rig.drain().await.expect("a third run");
        assert_eq!(rig.state(1), Some(State::Done));
    });
}

#[test]
fn a_manifest_that_times_out_every_time_fails_the_chapter_as_timed_out() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(2));
        route(&api, &manifest_path(), slow).await;
        let mut setup = Setup::on(&api.uri());
        setup.limits.manifest_receive = Duration::from_millis(500);
        let rig = rig(setup);
        assert_eq!(ends(&rig).await, State::Failed(Failure::TimedOut));
        assert_eq!(manifest_requests(&api).await, 4);
    });
}

#[test]
fn a_chapter_with_no_content_yet_fails_as_not_found() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut body = images(1, &book(AKIRA), &[]);
        body["data"]["scrapingStatus"] = "process".into();
        mount(&api, 1, &body).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(ends(&rig).await, State::Failed(Failure::NotFound));
    });
}

#[test]
fn a_chapter_the_server_scrapes_again_is_downloaded_with_the_pages_it_still_has() {
    on_runtime(async {
        let (api, raw) = fixture().await;
        raw.serve("/1-1.webp", vec![raw::whole(b"page-1")]);
        let mut body = images(1, &book(AKIRA), &[(raw.url("/1-1.webp"), None)]);
        body["data"]["scrapingStatus"] = "process".into();
        mount(&api, 1, &body).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(ends(&rig).await, State::Done);
        assert_eq!(std::fs::read(rig.file(1, PAGE)).expect("file"), b"page-1");
    });
}

#[test]
fn a_text_chapter_has_no_file_and_is_done() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut body = images(1, &book(AKIRA), &[]);
        body["data"]["contentType"] = "text".into();
        body["data"]["content"] = "# Hi".into();
        mount(&api, 1, &body).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(ends(&rig).await, State::Done);
        assert!(!rig.has_directory(1));
    });
}

#[test]
fn a_document_chapter_is_saved_as_one_file() {
    on_runtime(async {
        let (api, raw) = fixture().await;
        raw.serve("/book.epub", vec![raw::whole(b"PK\x03\x04-bytes")]);
        let mut body = images(1, &book(AKIRA), &[]);
        body["data"]["contentType"] = "document".into();
        body["data"]["documentPath"] = raw.url("/book.epub").into();
        body["data"]["documentFormat"] = "epub".into();
        mount(&api, 1, &body).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(ends(&rig).await, State::Done);
        let saved = std::fs::read(rig.file(1, "document.epub")).expect("file");
        assert_eq!(saved, b"PK\x03\x04-bytes");
    });
}

#[test]
fn manifests_are_planned_four_at_a_time() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let counting = Arc::new(Counting::together(4));
        let mut setup = Setup::on(&api.uri());
        setup.limits.running = 10;
        setup.manifests = Some(counting.clone());
        let rig = rig(setup);
        let numbers: Vec<u32> = (1..=10).collect();
        rig.queue(&numbers).await;
        let _engine = rig.start();
        until("all done", || rig.all_done(&numbers)).await;
        assert_eq!((counting.most(), counting.asked()), (4, 10));
    });
}

#[test]
fn a_task_that_panics_fails_its_chapter_and_frees_its_slot() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut setup = Setup::on(&api.uri());
        setup.limits.running = 1;
        setup.manifests = Some(Arc::new(Panicking));
        let rig = rig(setup);
        rig.queue(&[1, 2]).await;
        let _engine = rig.start();
        // With one slot, the second chapter starts only if the first one gave its slot back.
        until("both end", || rig.ended(1) && rig.ended(2)).await;
        let failed = State::Failed(Failure::Unknown);
        assert_eq!((rig.state(1), rig.state(2)), (Some(failed), Some(failed)));
    });
}

#[test]
fn planning_waits_for_the_server_and_goes_on_when_it_answers() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let counting = Arc::new(Counting::default());
        let switch = Switch::new(Link::Unreachable);
        let mut setup = Setup::on(&api.uri());
        setup.manifests = Some(counting.clone());
        setup.reach = Some(switch.clone());
        let rig = rig(setup);
        rig.queue(&[1, 2]).await;
        let _engine = rig.start();
        let waiting = State::Queued(Queued::Waiting(Waiting::Connection));
        until("both wait", || rig.is(1, waiting) && rig.is(2, waiting)).await;
        tokio::time::sleep(AWHILE).await;
        assert_eq!(counting.asked(), 0);
        switch.set(Link::Reachable);
        until("both done", || rig.all_done(&[1, 2])).await;
        assert_eq!(counting.asked(), 2);
    });
}

/// Three chapters of two pages: two of `AKIRA`, one of `BERSERK`, the second chapter pausing in
/// the middle of its first page.
fn serve_sizes(raw: &Raw, gate: &Arc<Gate>) {
    let held = raw::paused(&[2; 30], &[2; 30], gate);
    let files = [
        ("/1-1", 100),
        ("/1-2", 50),
        ("/2-2", 10),
        ("/3-1", 7),
        ("/3-2", 8),
    ];
    for (stem, size) in files {
        raw.serve(&format!("{stem}.webp"), vec![raw::whole(&vec![1; size])]);
    }
    raw.serve("/2-1.webp", vec![held]);
}

async fn three_books(gate: &Arc<Gate>) -> (HttpMock, Rig) {
    let (api, raw) = fixture().await;
    serve_sizes(&raw, gate);
    for (number, owner) in [(1, AKIRA), (2, AKIRA), (3, BERSERK)] {
        mount_two(&api, &raw, (number, owner)).await;
    }
    let mut setup = Setup::on(&api.uri());
    setup.limits.running = 1;
    let rig = rig(setup);
    rig.library.shelve(&book(BERSERK), &[chapter(3)]);
    (api, rig)
}

fn totals_of(rig: &Rig, owner: &str) -> Totals {
    rig.downloads.totals_of(&book(owner)).expect("totals")
}

fn done_totals(chapters: u32, files: u32, bytes: u64) -> Totals {
    Totals {
        chapters,
        files,
        size: ByteCount::new(bytes),
    }
}

#[test]
fn the_counts_leave_out_a_file_that_is_still_being_written() {
    on_runtime(async {
        let gate = Gate::new();
        let (_api, rig) = three_books(&gate).await;
        rig.queue(&[1, 2]).await;
        let _engine = rig.start();
        // The gate is reached once the server has sent its bytes; the temporary file appears when
        // the client has read them, so wait for both.
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        assert_eq!(totals_of(&rig, AKIRA), done_totals(1, 2, 150));
        gate.open();
        let third = Selection::Chapters(vec![chapter(3)]);
        rig.downloads
            .apply(Request::Download, &third)
            .await
            .expect("queue");
        until("all done", || rig.all_done(&[1, 2, 3])).await;
        assert_eq!(
            rig.downloads.totals().expect("totals").size,
            ByteCount::new(235)
        );
        let own = rig.downloads.totals_of(&book(BERSERK)).expect("totals");
        assert_eq!((own.chapters, own.size), (1, ByteCount::new(15)));
    });
}

#[test]
fn the_cover_is_pinned_with_the_first_download_and_released_with_the_last() {
    on_runtime(async {
        let (api, raw) = fixture().await;
        raw.serve("/1-1.webp", vec![raw::whole(b"a")]);
        raw.serve("/1-2.webp", vec![raw::whole(b"b")]);
        mount_two(&api, &raw, (1, AKIRA)).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        assert_eq!(
            rig.pins.held(),
            vec![(AKIRA.to_owned(), "download:guest".to_owned())]
        );
        let _engine = rig.start();
        until("done", || rig.is(1, State::Done)).await;
        let all = Selection::Book(book(AKIRA));
        rig.downloads
            .apply(Request::Delete, &all)
            .await
            .expect("delete");
        assert_eq!(rig.pins.held(), Vec::new());
        assert!(!rig.has_directory(1));
    });
}

/// Chapter 1 with its first page done and its second paused mid-file.
async fn mid_file() -> (HttpMock, Raw, Rig, Arc<Gate>) {
    let (api, raw) = fixture().await;
    let gate = Gate::new();
    raw.serve("/1-1.webp", vec![raw::whole(b"first")]);
    raw.serve("/1-2.webp", vec![raw::paused(b"sec", b"ond", &gate)]);
    mount_two(&api, &raw, (1, AKIRA)).await;
    let rig = rig(Setup::on(&api.uri()));
    rig.queue(&[1]).await;
    (api, raw, rig, gate)
}

fn this_chapter() -> Selection {
    Selection::Chapters(vec![chapter(1)])
}

#[test]
fn a_pause_in_the_middle_of_a_file_drops_it_and_keeps_the_finished_ones() {
    on_runtime(async {
        let (_api, raw, rig, gate) = mid_file().await;
        let _engine = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.downloads
            .apply(Request::Pause, &this_chapter())
            .await
            .expect("pause");
        until("the temporary file is gone", || rig.is_quiet()).await;
        assert_eq!(rig.state(1), Some(State::Paused));
        assert!(rig.file(1, PAGE).exists());
        gate.open();
        tokio::time::sleep(AWHILE).await;
        assert!(!rig.file(1, SECOND).exists());
        rig.downloads
            .apply(Request::Resume, &this_chapter())
            .await
            .expect("resume");
        until("done", || rig.is(1, State::Done)).await;
        assert_eq!((raw.hits("/1-1.webp"), raw.hits("/1-2.webp")), (1, 2));
        assert_eq!(std::fs::read(rig.file(1, SECOND)).expect("file"), b"second");
    });
}

#[test]
fn a_delete_in_the_middle_of_a_file_leaves_nothing_behind() {
    on_runtime(async {
        let (_api, _raw, rig, gate) = mid_file().await;
        let _engine = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.downloads
            .apply(Request::Delete, &this_chapter())
            .await
            .expect("delete");
        until("the temporary file is gone", || rig.is_quiet()).await;
        gate.open();
        tokio::time::sleep(AWHILE).await;
        assert_eq!(rig.state(1), None);
        assert!(rig.is_quiet());
        assert!(!rig.has_directory(1));
        assert_eq!(rig.pins.held(), Vec::new());
    });
}

/// Whether a reconcile leaves nothing of chapter 1.
fn is_swept(rig: &Rig) -> bool {
    rig.downloads.reconcile().expect("reconcile");
    rig.is_quiet() && !rig.has_directory(1)
}

/// The rest of the file may be on the disk before the delete stops the transfer: what is left
/// then goes with the reconcile the next run starts with.
#[test]
fn a_file_that_ends_while_its_chapter_is_deleted_is_not_kept() {
    on_runtime(async {
        let (_api, _raw, rig, gate) = mid_file().await;
        let running = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        gate.open();
        rig.downloads
            .apply(Request::Delete, &this_chapter())
            .await
            .expect("delete");
        rig.engine.cancel(&rig.engine.scope());
        running.await.expect("joined").expect("the run ends");
        until("nothing is left", || is_swept(&rig)).await;
        assert_eq!(rig.state(1), None);
    });
}

#[test]
fn a_cancel_drops_the_transfer_and_a_late_write_stores_nothing() {
    on_runtime(async {
        let (_api, _raw, rig, gate) = mid_file().await;
        let running = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.engine.cancel(&rig.engine.scope());
        running.await.expect("joined").expect("the run ends");
        assert!(rig.is_quiet());
        gate.open();
        tokio::time::sleep(AWHILE).await;
        assert!(!rig.file(1, SECOND).exists());
        assert!(matches!(rig.state(1), Some(State::Running(_))));
    });
}

#[test]
fn a_sign_out_ends_the_run_and_what_arrives_after_it_is_dropped() {
    on_runtime(async {
        let (_api, _raw, rig, gate) = mid_file().await;
        let running = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.session.detach();
        running.await.expect("joined").expect("the run ends");
        assert!(rig.is_quiet());
        gate.open();
        tokio::time::sleep(AWHILE).await;
        assert!(!rig.file(1, SECOND).exists());
        assert!(matches!(rig.state(1), Some(State::Running(_))));
    });
}

/// The rest of the file races the end of the run: the bytes may reach the disk, the record of
/// the session that is over may not say so.
#[test]
fn a_file_that_ends_while_a_sign_out_ends_the_run_is_not_recorded() {
    on_runtime(async {
        let (_api, _raw, rig, gate) = mid_file().await;
        let running = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        rig.session.detach();
        gate.open();
        running.await.expect("joined").expect("the run ends");
        assert!(rig.is_quiet());
        let record = rig.downloads.record(&chapter(1)).expect("read");
        let files = record.expect("a record").files;
        let stored: Vec<_> = files.iter().map(|file| file.length.is_some()).collect();
        assert_eq!(stored, [true, false]);
        assert!(matches!(rig.state(1), Some(State::Running(_))));
    });
}

/// A chapter whose second page pauses, then comes whole; the disk leaves its temporary file
/// behind when the transfer stops, as a process that is killed does.
async fn killed_mid_file() -> (HttpMock, Arc<Gate>, Rig) {
    let (api, raw) = fixture().await;
    let gate = Gate::new();
    raw.serve("/1-1.webp", vec![raw::whole(b"first")]);
    let answers = vec![raw::paused(b"sec", b"ond", &gate), raw::whole(b"second")];
    raw.serve("/1-2.webp", answers);
    mount_two(&api, &raw, (1, AKIRA)).await;
    let mut setup = Setup::on(&api.uri());
    setup.fault = Some(Mode::Killed);
    let first = rig(setup);
    stop_midway(&first, &gate).await;
    (api, gate, first)
}

/// The transfer built again over the store and the directory of the one that was killed.
fn built_again(api: &HttpMock, first: Rig) -> Rig {
    let mut again = Setup::on(&api.uri());
    again.before = Some(Before {
        database: first.database,
        library: first.library,
        directory: first.directory,
    });
    rig(again)
}

fn planned_again(rig: &Rig) -> u32 {
    rig.downloads.reconcile().expect("reconcile").planned_again
}

/// Runs the first chapter until its second page is half written, then stops the run.
async fn stop_midway(rig: &Rig, gate: &Gate) {
    rig.queue(&[1]).await;
    let running = rig.start();
    until("mid-file", || gate.reached() && rig.is_writing()).await;
    rig.engine.cancel(&rig.engine.scope());
    running.await.expect("joined").expect("the run ends");
}

#[test]
fn a_transfer_killed_after_part_of_a_body_is_planned_again_when_the_crate_is_built_again() {
    on_runtime(async {
        let (api, gate, first) = killed_mid_file().await;
        let root = first.directory.path().to_path_buf();
        assert!(
            !temporaries_in(&root).is_empty(),
            "a kill leaves the temporary file"
        );
        let second = built_again(&api, first);
        assert_eq!(planned_again(&second), 1);
        assert!(temporaries_in(&root).is_empty());
        assert!(!second.file(1, SECOND).exists());
        assert_eq!(second.state(1), Some(State::QUEUED));
        gate.open();
        let _engine = second.start();
        until("done", || second.is(1, State::Done)).await;
        assert_eq!(
            std::fs::read(second.file(1, SECOND)).expect("file"),
            b"second"
        );
    });
}

#[test]
fn a_second_run_while_one_is_live_is_refused_and_touches_nothing() {
    on_runtime(async {
        let (_api, _raw, rig, gate) = mid_file().await;
        let first = rig.start();
        until("mid-file", || gate.reached() && rig.is_writing()).await;
        let second = rig.start().await.expect("joined");
        assert_eq!(second.err(), Some(AlreadyRunning));
        assert!(rig.is_writing());
        assert!(matches!(rig.state(1), Some(State::Running(_))));
        rig.engine.cancel(&rig.engine.scope());
        first.await.expect("joined").expect("the first run ends");
        gate.open();
        let again = rig.start();
        until("done", || rig.is(1, State::Done)).await;
        again.abort();
    });
}

#[test]
fn at_most_four_chapters_run_at_once_by_default() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let counting = Arc::new(Counting::together(4));
        let mut setup = Setup::on(&api.uri());
        setup.limits.running = Limits::default().running;
        setup.limits.planning = 10;
        setup.manifests = Some(counting.clone());
        let rig = rig(setup);
        let numbers: Vec<u32> = (1..=10).collect();
        rig.queue(&numbers).await;
        let _engine = rig.start();
        until("all done", || rig.all_done(&numbers)).await;
        assert_eq!((Limits::default().running, counting.most()), (4, 4));
    });
}

/// A chapter of one page of 100 bytes that stops half way at `gate`.
async fn mount_held(api: &HttpMock, raw: &Raw, (gate, number): (&Arc<Gate>, u32)) {
    let held = raw::paused(&[1; 50], &[1; 50], gate);
    raw.serve(&format!("/{number}-1.webp"), vec![held]);
    let pages = [(raw.url(&format!("/{number}-1.webp")), None)];
    mount(api, number, &images(number, &book(AKIRA), &pages)).await;
}

fn one_is(rig: &Rig, state: State) -> bool {
    rig.is(1, state) || rig.is(2, state)
}

#[test]
fn the_free_space_floor_holds_across_the_files_in_transfer() {
    on_runtime(async {
        let (api, raw) = fixture().await;
        let gate = Gate::new();
        mount_held(&api, &raw, (&gate, 1)).await;
        mount_held(&api, &raw, (&gate, 2)).await;
        let mut setup = Setup::on(&api.uri());
        setup.limits.running = 2;
        // Room for one file of 100 bytes and not for two, with one byte to keep.
        setup.limits.min_free = ByteCount::new(1);
        setup.fault = Some(Mode::Free(ByteCount::new(150)));
        let rig = rig(setup);
        rig.queue(&[1, 2]).await;
        let _engine = rig.start();
        let full = State::Failed(Failure::StorageFull);
        until("one chapter has no room", || one_is(&rig, full)).await;
        gate.open();
        until("the other is done", || one_is(&rig, State::Done)).await;
    });
}

#[test]
fn a_drain_over_held_chapters_releases_them_when_the_server_answers_and_ends_when_it_does_not() {
    on_runtime(held_drain());
}

async fn held_drain() {
    let api = HttpMock::start().await;
    mount_text_chapter(&api, 1).await;
    let switch = Switch::new(Link::Unreachable);
    let mut setup = Setup::on(&api.uri());
    setup.reach = Some(switch.clone());
    let rig = rig(setup);
    rig.queue(&[1]).await;
    drained(&rig).await;
    assert_held_by_the_connection(&rig);
    // The server answers again: the short run the shell starts releases it and finishes it.
    switch.set(Link::Reachable);
    drained(&rig).await;
    assert!(rig.is(1, State::Done));
}

/// A drain ends by itself, also over chapters that are held: held is not pending.
async fn drained(rig: &Rig) {
    assert_eq!(rig.drain().await, Ok(gatuno_downloads::Drained::Idle));
}

fn assert_held_by_the_connection(rig: &Rig) {
    let waiting = State::Queued(Queued::Waiting(Waiting::Connection));
    assert!(rig.is(1, waiting));
    let work = rig.downloads.watch_work().current();
    assert_eq!(work, gatuno_downloads::Work::HeldByConnection);
}

/// A chapter of text: done with no file.
async fn mount_text_chapter(api: &HttpMock, number: u32) {
    let mut body = images(number, &book(AKIRA), &[]);
    body["data"]["contentType"] = "text".into();
    body["data"]["content"] = "# Hi".into();
    mount(api, number, &body).await;
}
