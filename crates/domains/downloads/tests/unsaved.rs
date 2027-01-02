//! A store that refuses to save how far a chapter is (#997), as a full disk does: the run ends,
//! the chapter is not failed for it, and a run with a working store takes it again.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::time::Duration;

use gatuno_downloads::{AlreadyRunning, Engine, Progress};
use gatuno_downloads::{Drained, Failure, Link, Queued, Request, Selection, State, Waiting, Work};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};

use common::fakes::{Mode, Panicking, Switch};
use common::refusing::{Reads, Refusals};
use common::rig::{Rig, Setup, images, mount, on_runtime, rig, route, until};
use common::{AKIRA, book, chapter, closed_port};

const PAGE: &str = "pages/0001.webp";

/// A store that refuses every write of a record in a state.
fn refusing_state(state: &str) -> String {
    format!(
        "CREATE TRIGGER refuse BEFORE INSERT ON downloads_chapters WHEN NEW.state = '{state}' \
         BEGIN SELECT RAISE(ABORT, 'refused'); END;"
    )
}

const REFUSE_WAITING: &str = "CREATE TRIGGER refuse BEFORE INSERT ON downloads_chapters \
    WHEN NEW.waiting IS NOT NULL BEGIN SELECT RAISE(ABORT, 'refused'); END;";

const REFUSE_LENGTHS: &str = "CREATE TRIGGER refuse BEFORE INSERT ON downloads_files \
    WHEN NEW.length IS NOT NULL BEGIN SELECT RAISE(ABORT, 'refused'); END;";

fn sql(rig: &Rig, text: &str) {
    rig.database.connection().execute_batch(text).expect("sql");
}

fn works(rig: &Rig) {
    sql(rig, "DROP TRIGGER refuse;");
}

/// A run of the queue, which has to end.
async fn ends(rig: &Rig) {
    let drained = tokio::time::timeout(Duration::from_secs(10), rig.drain()).await;
    assert_eq!(drained.expect("the run ends"), Ok(Drained::Idle));
}

/// The manifest of chapter `number` answers 404, and is asked `times`.
async fn missing(api: &HttpMock, number: u32, times: u64) {
    let target = format!("/chapters/{}", chapter(number).as_str());
    Mock::given(method("GET"))
        .and(path(target))
        .respond_with(ResponseTemplate::new(404))
        .expect(times)
        .mount(api.server())
        .await;
}

/// A chapter of one page, which is asked `times`.
async fn paged(api: &HttpMock, number: u32, times: u64) {
    let target = format!("/p{number}.webp");
    let url = format!("{}{target}", api.uri());
    mount(api, number, &images(number, &book(AKIRA), &[(url, None)])).await;
    Mock::given(method("GET"))
        .and(path(target))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7_u8; 64]))
        .expect(times)
        .mount(api.server())
        .await;
}

/// A chapter of one page on a host that is away, whose manifest is asked `times`.
async fn away(api: &HttpMock, number: u32, times: u64) {
    let url = format!("{}/p{number}.webp", closed_port());
    let body = images(number, &book(AKIRA), &[(url, None)]);
    Mock::given(method("GET"))
        .and(path(format!("/chapters/{}", chapter(number).as_str())))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .expect(times)
        .mount(api.server())
        .await;
}

fn refusing(api: &HttpMock) -> (Rig, Arc<Refusals>) {
    let refusals = Arc::new(Refusals::default());
    let mut setup = Setup::on(&api.uri());
    setup.refusals = Some(Arc::clone(&refusals));
    (rig(setup), refusals)
}

fn running(rig: &Rig, number: u32) -> bool {
    matches!(rig.state(number), Some(State::Running(_)))
}

const MISSING: State = State::Failed(Failure::NotFound);

const WAITS: State = State::Queued(Queued::Waiting(Waiting::Connection));

#[test]
fn a_run_ends_when_a_failure_cannot_be_saved_and_the_next_one_saves_it() {
    on_runtime(async {
        let api = HttpMock::start().await;
        // Once in each run: the run that cannot save it does not ask again.
        missing(&api, 1, 2).await;
        paged(&api, 2, 1).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1, 2]).await;
        sql(&rig, &refusing_state("failed"));
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        assert!(rig.is(2, State::Done), "the other chapter is not failed");
        // The queue has work still: the shell runs it again.
        assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, MISSING));
    });
}

#[test]
fn a_done_that_cannot_be_saved_fails_nothing_and_fetches_no_file_again() {
    on_runtime(async {
        let api = HttpMock::start().await;
        paged(&api, 1, 1).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, &refusing_state("done"));
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        assert!(rig.file(1, PAGE).exists());
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, State::Done));
        assert!(rig.file(1, PAGE).exists());
    });
}

#[test]
fn a_file_whose_length_cannot_be_saved_does_not_fail_its_chapter() {
    on_runtime(async {
        let api = HttpMock::start().await;
        paged(&api, 1, 2).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, REFUSE_LENGTHS);
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        assert!(rig.file(1, PAGE).exists(), "the file stays");
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, State::Done));
    });
}

#[test]
fn a_run_ends_when_a_wait_of_a_task_cannot_be_saved() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let away = format!("{}/p1.webp", closed_port());
        mount(&api, 1, &images(1, &book(AKIRA), &[(away, None)])).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, REFUSE_WAITING);
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, WAITS), "{:?}", rig.state(1));
    });
}

#[test]
fn a_run_ends_when_the_gate_cannot_save_that_a_chapter_waits() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let reach = Switch::new(Link::Unreachable);
        let mut setup = Setup::on(&api.uri());
        setup.reach = Some(reach);
        let rig = rig(setup);
        rig.queue(&[1]).await;
        sql(&rig, REFUSE_WAITING);
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED));
    });
}

#[test]
fn a_run_ends_when_no_chapter_can_be_started() {
    on_runtime(async {
        let api = HttpMock::start().await;
        missing(&api, 1, 1).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, &refusing_state("running"));
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED));
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, MISSING));
    });
}

#[test]
fn a_run_ends_when_the_reconcile_cannot_queue_a_running_chapter_again() {
    on_runtime(async {
        let api = HttpMock::start().await;
        missing(&api, 1, 1).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, "UPDATE downloads_chapters SET state = 'running';");
        sql(&rig, &refusing_state("queued"));
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, MISSING));
    });
}

#[test]
fn a_run_ends_when_the_failure_of_a_task_that_died_cannot_be_saved() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut setup = Setup::on(&api.uri());
        setup.manifests = Some(Arc::new(Panicking));
        let rig = rig(setup);
        rig.queue(&[1]).await;
        sql(&rig, &refusing_state("failed"));
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        ends(&rig).await;
        // After the second in a row the next run does not start it.
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED), "{:?}", rig.state(1));
    });
}

#[test]
fn a_disk_that_takes_neither_files_nor_records_fails_no_chapter() {
    on_runtime(async {
        let api = HttpMock::start().await;
        paged(&api, 1, 1).await;
        paged(&api, 2, 1).await;
        let mut setup = Setup::on(&api.uri());
        setup.fault = Some(Mode::FullAfter(10));
        let rig = rig(setup);
        rig.queue(&[1, 2]).await;
        sql(&rig, &refusing_state("failed"));
        ends(&rig).await;
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        assert!(running(&rig, 2), "{:?}", rig.state(2));
        assert_eq!(rig.temporaries().len(), 0);
    });
}

#[test]
fn one_refusal_is_not_tried_again_by_its_run_and_at_once_by_the_next() {
    on_runtime(async {
        let api = HttpMock::start().await;
        // Both runs ask for the manifest; the files are there for the second.
        paged(&api, 1, 1).await;
        let (rig, refusals) = refusing(&api);
        rig.queue(&[1]).await;
        refusals.writes(State::Done, 1);
        ends(&rig).await;
        assert_eq!(refusals.refused(), 1);
        assert!(running(&rig, 1), "{:?}", rig.state(1));
        ends(&rig).await;
        assert!(rig.is(1, State::Done));
    });
}

#[test]
fn a_start_that_was_refused_once_is_left_to_the_next_run() {
    on_runtime(async {
        let api = HttpMock::start().await;
        missing(&api, 1, 1).await;
        let (rig, refusals) = refusing(&api);
        rig.queue(&[1]).await;
        refusals.writes(State::Running(Progress::EMPTY), 1);
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED));
        ends(&rig).await;
        assert!(rig.is(1, MISSING));
    });
}

#[test]
fn the_runs_after_a_second_refusal_leave_the_server_alone_for_a_pause() {
    on_runtime(async {
        let api = HttpMock::start().await;
        missing(&api, 1, 3).await;
        let mut setup = Setup::on(&api.uri());
        setup.limits.host_pause_first = Duration::from_secs(1);
        let rig = rig(setup);
        rig.queue(&[1]).await;
        sql(&rig, &refusing_state("failed"));
        ends(&rig).await;
        ends(&rig).await;
        // Asked twice; the next runs ask nothing while the pause is on.
        ends(&rig).await;
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED));
        tokio::time::sleep(Duration::from_millis(1100)).await;
        works(&rig);
        ends(&rig).await;
        assert!(rig.is(1, MISSING));
    });
}

#[test]
fn a_chapter_the_user_resumes_does_not_sit_out_the_pause() {
    on_runtime(async {
        let api = HttpMock::start().await;
        missing(&api, 1, 3).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, &refusing_state("failed"));
        ends(&rig).await;
        ends(&rig).await;
        works(&rig);
        let one = Selection::Chapters(vec![chapter(1)]);
        let paused = rig.downloads.apply(Request::Pause, &one).await;
        paused.expect("paused");
        let resumed = rig.downloads.apply(Request::Resume, &one).await;
        resumed.expect("resumed");
        ends(&rig).await;
        assert!(rig.is(1, MISSING));
    });
}

#[test]
fn a_queue_that_cannot_be_read_ends_a_run_with_no_transfer() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let (rig, refusals) = refusing(&api);
        rig.queue(&[1]).await;
        refusals.reads(Reads::Fail);
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED));
    });
}

async fn drain(engine: Arc<Engine>) -> Result<Drained, AlreadyRunning> {
    engine.drain().await.map(|run| run.how)
}

#[test]
fn a_queue_that_cannot_be_read_drops_no_transfer_and_ends_the_run_after_it() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let (rig, refusals) = refusing(&api);
        let slow = ResponseTemplate::new(404).set_delay(Duration::from_millis(300));
        let target = format!("/chapters/{}", chapter(1).as_str());
        route(&api, &target, slow).await;
        rig.queue(&[1]).await;
        let engine = Arc::clone(&rig.engine);
        let draining = tokio::spawn(drain(engine));
        until("the chapter runs", || running(&rig, 1)).await;
        refusals.reads(Reads::Fail);
        // A write wakes the run, which cannot read the queue then.
        rig.queue(&[2]).await;
        until("the chapter ends", || rig.is(1, MISSING)).await;
        let drained = tokio::time::timeout(Duration::from_secs(10), draining).await;
        let drained = drained.expect("the run ends").expect("joined");
        assert_eq!(drained, Ok(Drained::Idle));
    });
}

#[test]
fn a_run_with_a_chapter_it_cannot_start_runs_the_one_it_lets_go() {
    on_runtime(async {
        let api = HttpMock::start().await;
        missing(&api, 2, 1).await;
        let (rig, refusals) = refusing(&api);
        rig.queue(&[1, 2]).await;
        // The second waits for a server that answers: the run lets it go as it starts.
        let second = chapter(2);
        sql(
            &rig,
            &format!(
                "UPDATE downloads_chapters SET waiting = 'connection' WHERE chapter_id = '{}';",
                second.as_str()
            ),
        );
        refusals.writes(State::Running(Progress::EMPTY), 1);
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED), "{:?}", rig.state(1));
        assert!(rig.is(2, MISSING), "{:?}", rig.state(2));
    });
}

#[test]
fn a_chapter_the_gate_could_not_hold_is_left_alone_by_the_run_that_met_it() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let refusals = Arc::new(Refusals::default());
        let mut setup = Setup::on(&api.uri());
        setup.refusals = Some(Arc::clone(&refusals));
        setup.reach = Some(Switch::new(Link::Unreachable));
        let rig = rig(setup);
        rig.queue(&[1, 2]).await;
        refusals.writes(WAITS, 1);
        ends(&rig).await;
        // The write of the second woke the run, which did not try the first again.
        assert!(rig.is(1, State::QUEUED), "{:?}", rig.state(1));
        assert!(rig.is(2, WAITS), "{:?}", rig.state(2));
    });
}

#[test]
fn a_state_that_is_saved_ends_the_count_of_the_refusals() {
    on_runtime(async {
        let api = HttpMock::start().await;
        // One for each of the four runs: a second refusal in a row would leave the last one out.
        away(&api, 1, 4).await;
        let refusals = Arc::new(Refusals::default());
        let mut setup = Setup::on(&api.uri());
        setup.refusals = Some(Arc::clone(&refusals));
        setup.limits.host_pause_first = Duration::from_millis(100);
        let rig = rig(setup);
        rig.queue(&[1]).await;
        refusals.writes(WAITS, 1);
        ends(&rig).await;
        ends(&rig).await;
        assert!(rig.is(1, WAITS), "saved by the second run");
        tokio::time::sleep(Duration::from_millis(500)).await;
        refusals.writes(WAITS, 1);
        ends(&rig).await;
        ends(&rig).await;
        assert!(rig.is(1, WAITS), "{:?}", rig.state(1));
    });
}

#[test]
fn a_length_refused_a_second_time_leaves_the_server_alone() {
    on_runtime(async {
        let api = HttpMock::start().await;
        // Twice, and not by the third run.
        paged(&api, 1, 2).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        sql(&rig, REFUSE_LENGTHS);
        ends(&rig).await;
        ends(&rig).await;
        ends(&rig).await;
        assert!(rig.is(1, State::QUEUED), "{:?}", rig.state(1));
    });
}
