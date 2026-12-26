//! What goes on while no run of the queue is live (#852): held chapters are let go when their
//! cause passes (`DOWN-C13`, `DOWN-O3`).

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::time::Duration;

use gatuno_device::NetworkKind;
use gatuno_downloads::{
    Drained, Link, Queued, Records, State, StoredRecords, Waiting, Watch, Work,
};
use gatuno_preferences::{BookType, DownloadNetwork};
use gatuno_testkit::HttpMock;

use common::fakes::{Counting, Switch};
use common::rig::{Rig, Setup, on_runtime, rig, until};
use common::{Users, user};

const RULE: State = State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork));
const SERVER: State = State::Queued(Queued::Waiting(Waiting::Connection));
const AWHILE: Duration = Duration::from_millis(250);
/// Only reached when the code under test is broken.
const LIMIT: Duration = Duration::from_secs(20);

/// The manifests a test counts, and the connection it switches.
struct Parts {
    counting: Arc<Counting>,
    switch: Arc<Switch>,
    rig: Rig,
}

/// A rig on `network` whose server is `switch`, with the user the test changes.
async fn parts(network: NetworkKind, switch: Arc<Switch>, users: Option<Arc<Users>>) -> Parts {
    let api = HttpMock::start().await;
    let counting = Arc::new(Counting::default());
    let mut setup = Setup::on(&api.uri());
    setup.manifests = Some(counting.clone());
    setup.reach = Some(switch.clone());
    setup.network_kind = network;
    setup.users = users;
    let rig = rig(setup);
    Parts {
        counting,
        switch,
        rig,
    }
}

/// Queues the chapters and runs the queue once, which leaves them held as `state`.
async fn held(rig: &Rig, numbers: &[u32], state: State) {
    rig.queue(numbers).await;
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
    for number in numbers {
        assert_eq!(rig.state(*number), Some(state));
    }
}

fn rule(rig: &Rig, book_type: BookType, network: DownloadNetwork) {
    let set = rig.settings.set_download_rule(book_type, network);
    set.expect("rule");
}

fn work(rig: &Rig) -> Work {
    rig.downloads.watch_work().current()
}

/// The next change of what the queue asks for, which must come.
async fn changed_work(watch: &mut Watch<Work>) -> Work {
    let next = tokio::time::timeout(LIMIT, watch.changed()).await;
    next.expect("a change").expect("the queue")
}

/// The next change of what the queue asks for, `None` when there is none for a while.
async fn next_work(watch: &mut Watch<Work>) -> Option<Work> {
    let next = tokio::time::timeout(AWHILE, watch.changed()).await;
    next.ok().flatten()
}

#[test]
fn relaxing_the_rule_asks_for_a_run_with_every_chapter_held_and_no_run_live() {
    on_runtime(async {
        let answers = Switch::new(Link::Reachable);
        let Parts { rig, counting, .. } = parts(NetworkKind::Metered, answers, None).await;
        held(&rig, &[1, 2], RULE).await;
        let _following = rig.engine.follow();
        // The rule of another type changes nothing for these.
        rule(&rig, BookType::Manga, DownloadNetwork::WifiAndMobile);
        tokio::time::sleep(AWHILE).await;
        assert_eq!(work(&rig), Work::HeldByNetwork);

        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);

        until("the queue asks for a run", || work(&rig) == Work::Pending).await;
        assert_eq!(counting.asked(), 0, "only a run starts chapters");
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2]));
    });
}

#[test]
fn a_rule_relaxed_before_the_process_ended_is_seen_at_the_next_start() {
    on_runtime(async {
        let answers = Switch::new(Link::Reachable);
        let Parts { rig, .. } = parts(NetworkKind::Metered, answers, None).await;
        held(&rig, &[1], RULE).await;
        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);
        let _following = rig.engine.follow();
        until("the queue asks for a run", || work(&rig) == Work::Pending).await;
    });
}

#[test]
fn an_unmetered_network_lets_go_and_no_network_at_all_does_not() {
    on_runtime(async {
        let answers = Switch::new(Link::Reachable);
        let Parts { rig, .. } = parts(NetworkKind::Metered, answers, None).await;
        held(&rig, &[1], RULE).await;
        let _following = rig.engine.follow();
        let mut seen = rig.downloads.watch_work();
        // Mobile data drops and comes back: the chapter is not started in between.
        rig.device.set_network(NetworkKind::None);
        assert_eq!(next_work(&mut seen).await, None);
        rig.device.set_network(NetworkKind::Metered);
        assert_eq!(next_work(&mut seen).await, None);
        rig.device.set_network(NetworkKind::Unmetered);
        assert_eq!(changed_work(&mut seen).await, Work::Pending);
    });
}

#[test]
fn a_server_that_is_back_asks_for_a_run_with_no_run_live() {
    on_runtime(async {
        let off = Switch::new(Link::Unreachable);
        let Parts { rig, switch, .. } = parts(NetworkKind::Unmetered, off, None).await;
        held(&rig, &[1, 2], SERVER).await;
        let _following = rig.engine.follow();
        let mut seen = rig.downloads.watch_work();
        assert_eq!(next_work(&mut seen).await, None);
        switch.set(Link::Reachable);
        assert_eq!(changed_work(&mut seen).await, Work::Pending);
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2]));
    });
}

#[test]
fn a_server_that_is_back_on_mobile_data_leaves_the_chapter_to_its_rule() {
    on_runtime(async {
        let off = Switch::new(Link::Unreachable);
        let Parts { rig, switch, .. } = parts(NetworkKind::Metered, off, None).await;
        held(&rig, &[1], SERVER).await;
        let _following = rig.engine.follow();
        let mut seen = rig.downloads.watch_work();
        switch.set(Link::Reachable);
        assert_eq!(changed_work(&mut seen).await, Work::HeldByNetwork);
        assert_eq!(next_work(&mut seen).await, None);
    });
}

#[test]
fn a_rule_relaxed_while_the_server_is_away_changes_the_cause_and_asks_for_no_run() {
    on_runtime(async {
        let answers = Switch::new(Link::Reachable);
        let Parts { rig, switch, .. } = parts(NetworkKind::Metered, answers, None).await;
        held(&rig, &[1], RULE).await;
        let _following = rig.engine.follow();
        switch.set(Link::Unreachable);
        let mut seen = rig.downloads.watch_work();
        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);
        assert_eq!(changed_work(&mut seen).await, Work::HeldByConnection);
        assert_eq!(next_work(&mut seen).await, None);
    });
}

/// The follower asks about the server first and gates the chapters later, on another thread.
#[test]
fn a_server_that_goes_after_it_was_asked_about_lets_no_held_chapter_go() {
    on_runtime(async {
        let away = Switch::falling();
        let Parts { rig, switch, .. } = parts(NetworkKind::Unmetered, away, None).await;
        switch.set(Link::Unreachable);
        held(&rig, &[1], SERVER).await;
        switch.set(Link::Reachable);
        let mut seen = rig.downloads.watch_work();
        let _following = rig.engine.follow();
        assert_eq!(next_work(&mut seen).await, None);
        assert_eq!(rig.state(1), Some(SERVER));
    });
}

#[test]
fn a_rule_relaxed_as_the_server_goes_leaves_the_chapter_to_the_connection() {
    on_runtime(async {
        let away = Switch::falling();
        let Parts { rig, .. } = parts(NetworkKind::Metered, away, None).await;
        held(&rig, &[1], RULE).await;
        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);
        let mut seen = rig.downloads.watch_work();
        let _following = rig.engine.follow();
        assert_eq!(changed_work(&mut seen).await, Work::HeldByConnection);
        assert_eq!(next_work(&mut seen).await, None);
    });
}

/// A new process takes the server for reachable until its first check. Neither the start nor the
/// short run of the held queue may start a chapter on that: each such start would ask the shell for
/// a run, and each run would hold the chapter again.
#[test]
fn a_new_process_starts_no_held_chapter_before_it_is_certain_the_server_answers() {
    on_runtime(async {
        let unsure = Switch::unsure(Link::Unreachable);
        let Parts { rig, counting, .. } = parts(NetworkKind::Unmetered, unsure, None).await;
        rig.queue(&[1]).await;
        let blocked = gatuno_downloads::Event::Blocked(Waiting::Connection);
        let reported = rig.downloads.report(&common::chapter(1), blocked);
        reported.expect("held");
        let mut seen = rig.downloads.watch_work();
        let _following = rig.engine.follow();
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert_eq!(next_work(&mut seen).await, None);
        assert_eq!((rig.state(1), counting.asked()), (Some(SERVER), 0));
    });
}

#[test]
fn the_short_run_of_a_held_queue_waits_for_the_check_and_then_runs_it() {
    on_runtime(async {
        let unsure = Switch::unsure(Link::Reachable);
        let Parts { rig, .. } = parts(NetworkKind::Unmetered, unsure, None).await;
        rig.queue(&[1]).await;
        let blocked = gatuno_downloads::Event::Blocked(Waiting::Connection);
        let reported = rig.downloads.report(&common::chapter(1), blocked);
        reported.expect("held");
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.is(1, State::Done));
    });
}

#[test]
fn a_flapping_server_and_a_flipping_rule_ask_for_one_run_each_time_they_let_go() {
    on_runtime(async {
        let answers = Switch::new(Link::Reachable);
        let Parts { rig, switch, .. } = parts(NetworkKind::Metered, answers, None).await;
        held(&rig, &[1], RULE).await;
        let _following = rig.engine.follow();
        let mut seen = rig.downloads.watch_work();
        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);
        assert_eq!(changed_work(&mut seen).await, Work::Pending);
        // Ready chapters are of a run: the changes back hold nothing and ask for nothing more.
        rule(&rig, BookType::Other, DownloadNetwork::WifiOnly);
        switch.set(Link::Unreachable);
        assert_eq!(next_work(&mut seen).await, None);
        // The run holds it again, and that is where it stays.
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert_eq!(changed_work(&mut seen).await, Work::HeldByConnection);
        assert_eq!(next_work(&mut seen).await, None);
    });
}

#[test]
fn the_chapters_of_the_user_who_comes_are_let_go_and_those_of_the_one_who_left_are_not() {
    on_runtime(async {
        let users = Users::guest();
        let (first, second) = (user('1'), user('2'));
        let answers = Switch::new(Link::Reachable);
        let made = parts(NetworkKind::Metered, answers, Some(Arc::clone(&users))).await;
        let rig = made.rig;
        users.sign_in(&second);
        held(&rig, &[2], RULE).await;
        users.sign_in(&first);
        held(&rig, &[1], RULE).await;
        users.sign_out();
        let _following = rig.engine.follow();

        rule(&rig, BookType::Other, DownloadNetwork::WifiAndMobile);
        tokio::time::sleep(AWHILE).await;
        users.sign_in(&second);

        until("the queue asks for a run", || work(&rig) == Work::Pending).await;
        let records = StoredRecords::new(Arc::clone(&rig.database), users);
        let everyone = records.everyone().expect("records");
        let states: Vec<_> = everyone.into_iter().map(|record| record.state).collect();
        assert_eq!(states, vec![State::QUEUED, RULE]);
    });
}
