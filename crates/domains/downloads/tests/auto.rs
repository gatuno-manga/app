//! The automatic download of new chapters (#570): the per-book value, the ledger of the chapters
//! seen, the check and what makes it due.
//!
//! The real `gatuno-http` over the scripted transport of `test-support`, which answers the check
//! request and records it, the real `gatuno-session` over the fake secret store, the in-memory
//! store, and the paused-time runner for the rules about time.

#![cfg(test)]

pub mod common;

use std::future::poll_fn;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use gatuno_core::{BookId, ChapterId};
use gatuno_device::{AppState, ElapsedRealtime};
use gatuno_downloads::{
    AutoDownload, BATCH, Baseline, Known, Ledger, Listed, Outcome, Readiness, Request, STALE_AFTER,
    Selection, Setting, Since, State, Tracked, WORKER_BUDGET, Wanted, decide,
};
use gatuno_http::Reachability;
use gatuno_testkit::block_on_paused;
use tokio::sync::oneshot;

use common::auto::{Address, Check, Resolver, Scraping, Sign, build, check, numbered};
use common::{Users, chapter, run, user};

const READY: Scraping = Scraping::Ready;

fn queued(check: &Check) -> Vec<u32> {
    (1..=40)
        .filter(|number| {
            check
                .downloads
                .state(&chapter(*number))
                .expect("state")
                .is_some()
        })
        .collect()
}

#[test]
fn turning_it_on_downloads_nothing_and_records_what_exists_as_seen() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY), (2, READY), (3, READY)]);
        assert_eq!(rig.auto.setting(&akira), Ok(Setting::Disabled));
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        assert_eq!(rig.auto.setting(&akira), Ok(Setting::Enabled));
        assert!(queued(&rig).is_empty());
        rig.publish(&akira, &[(1, READY), (2, READY), (3, READY), (4, READY)]);
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![4]);
    });
}

#[test]
fn turned_on_with_the_server_away_the_next_check_records_what_exists_and_queues_nothing() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        rig.http.set_reachability(Reachability::Unreachable);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        assert_eq!(rig.auto.setting(&akira), Ok(Setting::Enabled));
        assert!(rig.server.asked().is_empty());
        rig.http.set_reachability(Reachability::Reachable);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
        rig.publish(&akira, &[(1, READY), (2, READY), (3, READY)]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![3]);
    });
}

#[test]
fn a_new_ready_chapter_is_queued_and_one_still_scraping_waits_for_the_next_check() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY), (3, Scraping::Running)]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2]);
        rig.publish(&akira, &[(1, READY), (2, READY), (3, READY)]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2, 3]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
    });
}

#[test]
fn with_a_language_chosen_only_its_new_chapters_are_queued() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.library.choose(Some("pt-BR"));
        rig.server.speak(2, "pt-BR");
        rig.server.speak(4, "pt-BR");
        rig.publish(&akira, &[(1, READY), (2, READY), (3, READY)]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2]);
        // What came out in another language meanwhile was seen: choosing all of them again
        // queues what comes out from now on, not that.
        rig.library.choose(None);
        rig.publish(&akira, &[(1, READY), (2, READY), (3, READY), (4, READY)]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2, 4]);
    });
}

#[test]
fn a_new_chapter_that_already_has_a_download_is_only_recorded_never_resumed() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        let by_hand = Selection::Chapters(vec![chapter(2)]);
        rig.downloads
            .apply(Request::Download, &by_hand)
            .await
            .expect("queue");
        rig.downloads
            .apply(Request::Pause, &by_hand)
            .await
            .expect("pause");
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert_eq!(rig.downloads.state(&chapter(2)), Ok(Some(State::Paused)));
        // It was recorded: once the download is deleted the check does not queue it again.
        rig.downloads
            .apply(Request::Delete, &by_hand)
            .await
            .expect("delete");
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
    });
}

#[test]
fn up_to_fifty_books_go_in_one_request_least_recently_checked_first() {
    run(async {
        let rig = check();
        let total = 120_u32;
        enable_many(&rig, total).await;
        let before = rig.server.asked().len();
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        let asked = rig.server.asked();
        let sizes: Vec<usize> = asked.iter().skip(before).map(Vec::len).collect();
        assert_eq!(sizes, vec![BATCH, BATCH, 20]);
        // Every book was checked by `set`, in the order of its turn-on; the full check goes on
        // from the one checked first.
        let first = asked.get(before).and_then(|ids| ids.first());
        assert_eq!(first.map(String::as_str), Some(numbered(1).as_str()));
    });
}

#[test]
fn a_book_never_checked_goes_before_one_checked_before() {
    run(async {
        let rig = check();
        let (older, newer) = (numbered(1), numbered(2));
        rig.publish(&older, &[(1, READY)]);
        rig.publish(&newer, &[(1, READY)]);
        rig.auto.set(&older, Setting::Enabled).await.expect("set");
        rig.ledger.turn_on(&newer).expect("on");
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        let asked = rig.server.asked();
        let last = asked.last().expect("asked");
        assert_eq!(
            last,
            &vec![newer.as_str().to_owned(), older.as_str().to_owned()]
        );
    });
}

#[test]
fn a_book_whose_chapters_fail_to_resolve_does_not_fail_the_others() {
    run(async {
        let rig = check();
        let (good, bad) = (numbered(1), numbered(2));
        rig.publish(&good, &[(1, READY)]);
        rig.publish(&bad, &[(11, READY)]);
        rig.auto.set(&good, Setting::Enabled).await.expect("set");
        rig.auto.set(&bad, Setting::Enabled).await.expect("set");
        rig.publish(&good, &[(1, READY), (2, READY)]);
        rig.publish(&bad, &[(11, READY), (12, READY)]);
        rig.server.resolve(&bad, Resolver::Fails);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2]);
        // Its chapters came back: the one it missed is still new.
        rig.server.resolve(&bad, Resolver::Works);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2, 12]);
    });
}

#[test]
fn nothing_happens_signed_out_or_with_no_server() {
    run(async {
        let signed_out = build(Sign::SignedOut, Address::Set, None);
        assert_eq!(
            signed_out.auto.check_within(WORKER_BUDGET).await,
            Outcome::SignedOut
        );
        let no_server = build(Sign::SignedIn, Address::Missing, None);
        assert_eq!(
            no_server.auto.check_within(WORKER_BUDGET).await,
            Outcome::NoServer
        );
        assert!(signed_out.server.asked().is_empty());
        assert!(no_server.server.asked().is_empty());
    });
}

#[test]
fn an_unreachable_server_is_not_asked_and_the_check_is_not_counted_as_tried() {
    block_on_paused(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        rig.http.set_reachability(Reachability::Unreachable);
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Offline);
        assert!(rig.server.asked().is_empty());
        // Not counted as tried: the check runs at once when the server answers again.
        rig.http.set_reachability(Reachability::Reachable);
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Done(0));
        assert_eq!(rig.server.asked().len(), 1);
    })
    .expect("runtime");
}

#[test]
fn a_check_is_skipped_when_one_ran_in_the_last_hour() {
    block_on_paused(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Done(0));
        tokio::time::advance(Duration::from_mins(59)).await;
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Skipped);
        tokio::time::advance(Duration::from_mins(2)).await;
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Done(0));
        assert_eq!(rig.server.asked().len(), 2);
        // The Worker does not wait for the hour.
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
    })
    .expect("runtime");
}

/// Publishes `total` books of one chapter each and turns them on, one after the other.
async fn enable_many(rig: &Check, total: u32) {
    for number in 1..=total {
        let each = numbered(number);
        rig.publish(&each, &[(1, READY)]);
        rig.auto.set(&each, Setting::Enabled).await.expect("set");
    }
}

async fn settle() {
    tokio::time::sleep(Duration::from_millis(50)).await;
}

/// The device comes to the foreground, after a moment in the background.
fn foreground(rig: &Check, millis: u64) {
    rig.device
        .set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(millis));
}

#[test]
fn a_check_runs_at_start_and_on_foreground_once_the_hour_is_up() {
    block_on_paused(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        let _following = rig.auto.follow();
        settle().await;
        assert_eq!(rig.server.asked().len(), 1);
        // Inside the hour: a foreground is skipped.
        foreground(&rig, 2);
        settle().await;
        assert_eq!(rig.server.asked().len(), 1);
        tokio::time::advance(Duration::from_mins(61)).await;
        foreground(&rig, 3);
        settle().await;
        assert_eq!(rig.server.asked().len(), 2);
    })
    .expect("runtime");
}

#[test]
fn a_check_runs_when_the_server_is_reachable_again_and_not_when_it_goes_away() {
    block_on_paused(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        let _following = rig.auto.follow();
        settle().await;
        tokio::time::advance(Duration::from_mins(61)).await;
        rig.http.set_reachability(Reachability::Unreachable);
        settle().await;
        assert_eq!(rig.server.asked().len(), 1);
        rig.http.set_reachability(Reachability::Reachable);
        settle().await;
        assert_eq!(rig.server.asked().len(), 2);
    })
    .expect("runtime");
}

#[test]
fn dropping_the_following_ends_the_checks() {
    block_on_paused(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        let following = rig.auto.follow();
        settle().await;
        drop(following);
        tokio::time::advance(Duration::from_mins(61)).await;
        rig.device
            .set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(5));
        settle().await;
        assert_eq!(rig.server.asked().len(), 1);
    })
    .expect("runtime");
}

#[test]
fn periodic_check_is_wanted_while_some_book_has_it_on() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        let mut wanted = rig.auto.watch_wanted();
        assert_eq!(wanted.current(), Wanted::NotWanted);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        assert_eq!(wanted.changed().await, Some(Wanted::Wanted));
        rig.auto.set(&akira, Setting::Disabled).await.expect("set");
        assert_eq!(wanted.changed().await, Some(Wanted::NotWanted));
    });
}

#[test]
fn a_book_turned_off_while_the_check_reads_it_gets_nothing() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        let ledger = rig.ledger.clone();
        let book = akira.clone();
        rig.server
            .during(move || ledger.turn_off(&book).expect("off"));
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
        assert_eq!(rig.auto.setting(&akira), Ok(Setting::Disabled));
    });
}

#[test]
fn a_book_turned_off_and_on_again_is_another_one_with_its_own_baseline() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        let before = rig.ledger.find(&akira).expect("find").expect("on");
        rig.auto.set(&akira, Setting::Disabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        let after = rig.ledger.find(&akira).expect("find").expect("on");
        assert_ne!(before.since, after.since);
        // The new turn-on has no baseline: the check records what exists, and queues nothing.
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
    });
}

#[test]
fn a_stop_or_an_empty_budget_ends_the_check_before_it_reads() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        assert_eq!(
            rig.auto.check_within(Duration::ZERO).await,
            Outcome::Stopped
        );
        assert!(rig.server.asked().is_empty());
    });
}

async fn released(late: oneshot::Sender<()>, time: Duration) {
    tokio::time::sleep(time).await;
    drop(late);
}

/// The server takes `time` for the request that runs.
fn slow(rig: &Check, time: Duration) -> impl Fn() + Send + Sync + use<> {
    let server = Arc::clone(&rig.server);
    move || {
        let (late, gate) = oneshot::channel::<()>();
        server.hold_until(gate);
        tokio::spawn(released(late, time));
    }
}

#[test]
fn a_check_that_runs_out_of_its_budget_asks_for_no_more_books() {
    assert_eq!(WORKER_BUDGET, Duration::from_mins(8));
    block_on_paused(async {
        let rig = check();
        turn_on_many(&rig, 60);
        once(&rig, slow(&rig, Duration::from_secs(2)));
        let budget = Duration::from_secs(1);
        assert_eq!(rig.auto.check_within(budget).await, Outcome::Stopped);
        assert_eq!(rig.server.asked().len(), 1);
        // The same check with the time it needs reads both batches.
        once(&rig, slow(&rig, Duration::from_secs(2)));
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert_eq!(rig.server.asked().len(), 3);
    })
    .expect("runtime");
}

/// Nobody asked for a check a signal started, so it has a budget of its own, shorter than the
/// Worker's (#772).
#[test]
fn a_check_of_the_foreground_stops_reading_after_two_minutes() {
    block_on_paused(async {
        let rig = check();
        turn_on_many(&rig, 60);
        once(&rig, slow(&rig, Duration::from_secs(119)));
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Done(0));
        assert_eq!(rig.server.asked().len(), 2);
        tokio::time::advance(STALE_AFTER).await;
        once(&rig, slow(&rig, Duration::from_secs(121)));
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Stopped);
        assert_eq!(rig.server.asked().len(), 3);
    })
    .expect("runtime");
}

#[test]
fn the_values_and_the_ledger_are_of_the_user_of_the_session() {
    run(async {
        let users = Users::guest();
        users.sign_in(&user('1'));
        let rig = build(Sign::SignedIn, Address::Set, Some(users.clone()));
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        let wanted = rig.auto.watch_wanted();
        assert_eq!(wanted.current(), Wanted::Wanted);
        users.sign_in(&user('2'));
        assert_eq!(rig.auto.setting(&akira), Ok(Setting::Disabled));
        assert_eq!(wanted.current(), Wanted::NotWanted);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert_eq!(rig.server.asked().len(), 1);
        users.sign_in(&user('1'));
        assert_eq!(rig.auto.setting(&akira), Ok(Setting::Enabled));
    });
}

#[test]
fn a_queued_chapter_is_of_the_user_and_pins_the_cover_of_its_book() {
    run(async {
        let users = Users::guest();
        users.sign_in(&user('1'));
        let rig = build(Sign::SignedIn, Address::Set, Some(users));
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        let record = rig.downloads.record(&chapter(2)).expect("record");
        assert_eq!(record.map(|each| each.book), Some(akira.clone()));
        assert_eq!(
            rig.pins.held(),
            vec![(akira.as_str().to_owned(), format!("download:{}", user('1')))]
        );
    });
}

/// Runs `act` the first time the server gets a request, and not again.
fn once(rig: &Check, act: impl Fn() + Send + Sync + 'static) {
    let fired = AtomicBool::new(false);
    rig.server.during(move || fire(&fired, &act));
}

fn fire(fired: &AtomicBool, act: &dyn Fn()) {
    if !fired.swap(true, Ordering::SeqCst) {
        act();
    }
}

/// Another user signs in.
fn switching(users: &Arc<Users>, tail: char) -> impl Fn() + Send + Sync + use<> {
    let users = Arc::clone(users);
    move || users.sign_in(&user(tail))
}

/// The book is turned off and on again.
fn flipping(ledger: &Arc<dyn Ledger>, book: &BookId) -> impl Fn() + Send + Sync + use<> {
    let (ledger, book) = (Arc::clone(ledger), book.clone());
    move || {
        ledger.turn_off(&book).expect("off");
        ledger.turn_on(&book).expect("on");
    }
}

#[test]
fn a_user_switch_during_the_check_ends_it_and_writes_nothing_under_the_new_owner() {
    block_on_paused(async {
        let users = Users::guest();
        users.sign_in(&user('1'));
        let rig = build(Sign::SignedIn, Address::Set, Some(users.clone()));
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        once(&rig, switching(&users, '2'));
        assert_eq!(
            rig.auto.check_if_stale(STALE_AFTER).await,
            Outcome::SessionChanged
        );
        assert!(queued(&rig).is_empty());
        assert!(rig.ledger.tracked().expect("tracked").is_empty());
        // The check cut short is not a check of the next user: it is not skipped for the hour.
        assert_eq!(rig.auto.check_if_stale(STALE_AFTER).await, Outcome::Done(0));
        // Nor did it record anything for the first: the chapter is still new for them.
        users.sign_in(&user('1'));
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2]);
    })
    .expect("runtime");
}

#[test]
fn a_book_turned_off_and_on_again_while_the_check_reads_it_gets_nothing() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY)]);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        once(&rig, flipping(&rig.ledger, &akira));
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
        // The new turn-on takes its own baseline, so the chapter that was new is not queued.
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
    });
}

#[test]
fn a_book_with_a_chapter_that_failed_to_resolve_takes_no_baseline() {
    run(async {
        let rig = check();
        let akira = numbered(1);
        rig.publish(&akira, &[(1, READY), (2, READY)]);
        rig.server.resolve(&akira, Resolver::NullElement);
        rig.auto.set(&akira, Setting::Enabled).await.expect("set");
        // Left out of the answer: nothing was baselined from the partial list.
        rig.server.resolve(&akira, Resolver::Works);
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(0));
        assert_eq!(rig.auto.check_book(&akira).await, Outcome::Done(0));
        assert!(queued(&rig).is_empty());
    });
}

/// Turns `total` books on in the ledger, with no check of them, so that none has a baseline.
fn turn_on_many(rig: &Check, total: u32) {
    for number in 1..=total {
        rig.ledger.turn_on(&numbered(number)).expect("on");
    }
}

/// Turns the book on, and signals `waiting` after the first poll. The first thing `set` awaits is
/// the turn, which the request that runs holds, so by then it stands in the queue of the turn.
async fn turn_on(auto: Arc<AutoDownload>, book: BookId, waiting: oneshot::Sender<()>) {
    let mut setting = pin!(auto.set(&book, Setting::Enabled));
    let mut waiting = Some(waiting);
    poll_fn(|context| {
        let polled = setting.as_mut().poll(context);
        waiting.take().map(|signal| signal.send(()));
        polled
    })
    .await
    .expect("set");
}

/// Turns the book on from another task, as the user does while a check runs. The request that runs
/// is answered only once that task waits for its turn: otherwise the check could take the next turn
/// before it.
fn toggling(rig: &Check, book: &BookId) -> impl Fn() + Send + Sync + use<> {
    let (auto, server) = (Arc::clone(&rig.auto), Arc::clone(&rig.server));
    let book = book.clone();
    move || {
        let (waiting, gate) = oneshot::channel();
        server.hold_until(gate);
        tokio::spawn(turn_on(Arc::clone(&auto), book.clone(), waiting));
    }
}

#[test]
fn a_book_turned_on_during_a_long_check_waits_for_one_request_not_for_the_check() {
    run(async {
        let rig = check();
        let akira = numbered(500);
        rig.publish(&akira, &[(1, READY)]);
        turn_on_many(&rig, 120);
        once(&rig, toggling(&rig, &akira));
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        let asked = rig.server.asked();
        let sizes: Vec<usize> = asked.iter().map(Vec::len).collect();
        assert_eq!(sizes, vec![BATCH, 1, BATCH, 20]);
        assert_eq!(asked.get(1), Some(&vec![akira.as_str().to_owned()]));
    });
}

#[test]
fn a_chapter_published_after_a_baseline_taken_during_the_check_is_queued() {
    run(async {
        let rig = check();
        turn_on_many(&rig, 50);
        // The check reads the ledger while this one, in its second request, has no baseline.
        let akira = numbered(500);
        rig.publish(&akira, &[(1, READY)]);
        rig.ledger.turn_on(&akira).expect("on");
        let toggle = toggling(&rig, &akira);
        let (server, requests) = (Arc::clone(&rig.server), AtomicUsize::new(0));
        let book = akira.clone();
        rig.server
            .during(move || match requests.fetch_add(1, Ordering::SeqCst) {
                // The turn-on takes the baseline between the two requests of the check.
                0 => toggle(),
                2 => server.list(&book, &[(1, READY), (2, READY)]),
                _ => (),
            });
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        assert_eq!(queued(&rig), vec![2]);
    });
}

fn listed(number: u32, readiness: Readiness) -> Listed {
    Listed {
        chapter: chapter(number),
        readiness,
        language: None,
    }
}

fn tracked(baseline: Baseline) -> Tracked {
    Tracked {
        book: BookId::new("123e4567-e89b-12d3-a456-426614174001").expect("id"),
        baseline,
        since: Since::new(1),
    }
}

#[test]
fn the_rule_records_everything_and_queues_nothing_without_a_baseline() {
    let all = [listed(1, Readiness::Ready), listed(2, Readiness::Pending)];
    let decision = decide(&tracked(Baseline::Missing), &all, &Known::default());
    assert!(decision.queue.is_empty());
    assert_eq!(decision.record.len(), 2);
}

#[test]
fn the_rule_queues_a_new_ready_chapter_and_leaves_a_pending_one() {
    let all = [
        listed(1, Readiness::Ready),
        listed(2, Readiness::Ready),
        listed(3, Readiness::Pending),
    ];
    let known = Known {
        seen: [chapter(1)].into(),
        ..Known::default()
    };
    let decision = decide(&tracked(Baseline::Taken), &all, &known);
    let expected: Vec<ChapterId> = vec![chapter(2)];
    assert_eq!(decision.queue, expected);
    assert!(!decision.record.contains(&chapter(3)));
}

#[test]
fn the_rule_only_records_a_new_chapter_that_has_a_download() {
    let all = [listed(2, Readiness::Pending)];
    let known = Known {
        held: [chapter(2)].into(),
        ..Known::default()
    };
    let decision = decide(&tracked(Baseline::Taken), &all, &known);
    assert!(decision.queue.is_empty());
    assert!(decision.record.contains(&chapter(2)));
}

#[test]
fn the_rule_queues_a_chapter_listed_twice_once() {
    let all = [listed(2, Readiness::Ready), listed(2, Readiness::Ready)];
    let decision = decide(&tracked(Baseline::Taken), &all, &Known::default());
    assert_eq!(decision.queue, vec![chapter(2)]);
}

fn in_language(number: u32, language: &str) -> Listed {
    Listed {
        language: Some(language.to_owned()),
        ..listed(number, Readiness::Ready)
    }
}

fn english() -> Known {
    Known {
        language: Some("en".to_owned()),
        ..Known::default()
    }
}

#[test]
fn the_rule_with_a_chosen_language_the_book_has_none_of_takes_every_one() {
    let all = [in_language(1, "pt-BR"), in_language(2, "es")];
    let decision = decide(&tracked(Baseline::Taken), &all, &english());
    assert_eq!(decision.queue, vec![chapter(1), chapter(2)]);
}

#[test]
fn the_rule_keeps_the_chosen_language_for_a_list_that_can_be_cut() {
    let all: Vec<Listed> = (1..=200)
        .map(|number| in_language(number, "pt-BR"))
        .collect();
    let decision = decide(&tracked(Baseline::Taken), &all, &english());
    assert!(decision.queue.is_empty());
    assert_eq!(decision.record.len(), 200);
}
