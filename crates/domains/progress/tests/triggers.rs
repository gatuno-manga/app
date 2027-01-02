//! When a run starts by itself (#568), on a paused clock. The numbers are those of "Progress
//! sync" in `docs/architecture/README.md`.

#![cfg(test)]
#![expect(clippy::excessive_nesting, reason = "a scenario reads top to bottom")]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;
pub mod triggers_support;

use std::sync::atomic::Ordering;
use std::time::Duration;

use gatuno_core::ErrorCode;
use gatuno_device::AppState;
use gatuno_http::Reachability;
use gatuno_progress::{RETRY_FIRST, RETRY_LIMIT, SAVE_LIMIT, SAVE_PAUSE, TRANSITION_GAP};
use gatuno_testkit::block_on_paused;
use tokio::sync::oneshot;
use triggers_support::{Answer, App, MARK, Who};

use common::{ADA, BOB, user};

fn run(test: impl Future<Output = ()>) {
    block_on_paused(test).unwrap();
}

#[test]
fn the_numbers_are_those_of_the_design() {
    let seconds = |each: Duration| each.as_secs();
    let numbers = [
        SAVE_PAUSE,
        SAVE_LIMIT,
        TRANSITION_GAP,
        RETRY_FIRST,
        RETRY_LIMIT,
    ];
    assert_eq!(numbers.map(seconds), [10, 60, 30, 30, 300]);
}

// `SYNC-C13`.

#[test]
fn a_run_starts_ten_seconds_after_the_last_save() {
    run(async {
        let app = App::running().await;
        app.save(1).await;
        app.at(5).await;
        app.save(2).await;
        app.at(14).await;
        assert!(app.moments().is_empty(), "each save starts the pause again");
        app.at(15).await;
        assert_eq!(app.moments(), [15]);
        app.at(600).await;
        assert_eq!(app.moments(), [15], "nothing more without a save");
    });
}

#[test]
fn reading_on_without_a_pause_still_sends_once_a_minute() {
    run(async {
        let app = App::running().await;
        for step in 0..26 {
            app.at(step * 5).await;
            app.save(u32::try_from(step).unwrap()).await;
        }
        // A minute after the first save that no run took, then the pause after the last one.
        app.at(200).await;
        let moments = app.moments();
        assert_eq!(moments, [60, 120, 135]);
    });
}

/// 60 pages at 2 s each, as the reader reports them: the opening and its first page, each move,
/// the read mark at 80% of the pages, and the close.
#[test]
fn reading_a_chapter_of_sixty_pages_sends_at_most_four_requests() {
    run(async {
        let app = App::running().await;
        app.save(0).await;
        app.opened().await;
        for page in 1..60 {
            app.at(u64::from(page) * 2).await;
            app.save(page).await;
            if page == 47 {
                app.mark(1).await;
            }
        }
        app.at(119).await;
        app.send_now().await;
        app.at(600).await;
        let moments = app.moments();
        assert!(moments.len() <= 4, "{moments:?}");
        assert!(!app.waits(), "all of it was sent");
    });
}

#[test]
fn a_change_of_chapter_or_a_close_sends_at_once_and_ends_the_pause() {
    run(async {
        let app = App::running().await;
        app.save(1).await;
        app.at(3).await;
        app.send_now().await;
        assert_eq!(app.moments(), [3]);
        app.at(100).await;
        assert_eq!(app.moments(), [3], "the pause was cancelled");
        app.send_now().await;
        assert_eq!(app.moments(), [3], "nothing waits, nothing is sent");
    });
}

#[test]
fn the_background_sends_at_once_what_waits() {
    run(async {
        let app = App::running().await;
        app.shown(AppState::Background).await;
        assert!(app.moments().is_empty(), "nothing waits");
        app.shown(AppState::Foreground).await;
        assert!(app.moments().is_empty(), "coming back sends nothing");
        app.save(4).await;
        app.at(2).await;
        app.shown(AppState::Background).await;
        assert_eq!(app.moments(), [2]);
    });
}

#[test]
fn an_opened_chapter_asks_the_server_also_with_nothing_to_send() {
    run(async {
        let app = App::running().await;
        app.at(1).await;
        app.opened().await;
        assert_eq!(app.moments(), [1]);
        assert!(app.requests()[0].pages.is_empty(), "a pull");
    });
}

// `SYNC-C1`.

#[test]
fn a_run_starts_at_the_start_of_a_signed_in_app_with_the_server_reachable() {
    run(async {
        let mut app = App::new(Who::Ada, Reachability::Reachable);
        app.start().await;
        assert_eq!(app.moments(), [0]);
    });
}

#[test]
fn a_second_transition_inside_the_interval_starts_no_run() {
    run(async {
        let mut app = App::new(Who::Ada, Reachability::Reachable);
        app.start().await;
        app.at(10).await;
        app.reach(Reachability::Unreachable).await;
        app.reach(Reachability::Reachable).await;
        assert_eq!(app.moments(), [0]);
        app.at(31).await;
        assert_eq!(app.moments(), [0], "it is not made up for later");
        app.reach(Reachability::Unreachable).await;
        app.reach(Reachability::Reachable).await;
        assert_eq!(app.moments(), [0, 31]);
    });
}

#[test]
fn a_sign_in_starts_a_run() {
    run(async {
        let mut app = App::new(Who::Guest, Reachability::Reachable);
        app.start().await;
        assert!(app.moments().is_empty());
        app.at(7).await;
        app.sign_in(ADA).await;
        assert_eq!(app.moments(), [7]);
    });
}

// `SYNC-O2`.

#[test]
fn a_save_while_the_server_is_unreachable_is_sent_when_it_is_reachable() {
    run(async {
        let app = App::running().await;
        app.reach(Reachability::Unreachable).await;
        app.save(3).await;
        app.send_now().await;
        app.opened().await;
        app.shown(AppState::Background).await;
        app.at(15).await;
        app.save(4).await;
        app.at(20).await;
        assert!(app.moments().is_empty());
        // Inside the interval of the start, and inside the pause of the last save: the save is
        // not held back by the interval, and does not wait for the pause either.
        app.reach(Reachability::Reachable).await;
        assert_eq!(app.moments(), [20]);
        assert!(!app.waits());
    });
}

// A guest.

#[test]
fn a_guest_is_never_synced() {
    run(async {
        let mut app = App::new(Who::Guest, Reachability::Reachable);
        app.start().await;
        app.save(1).await;
        app.send_now().await;
        app.opened().await;
        app.shown(AppState::Background).await;
        app.reach(Reachability::Unreachable).await;
        app.reach(Reachability::Reachable).await;
        app.at(3600).await;
        assert!(app.moments().is_empty());
    });
}

// A failed run.

fn failing(times: usize) -> impl Iterator<Item = Answer> {
    std::iter::repeat_with(|| Answer::Fails(ErrorCode::ServerError)).take(times)
}

#[test]
fn a_failed_run_is_tried_again_with_a_doubled_delay_up_to_five_minutes() {
    run(async {
        let app = App::running().await;
        app.next(failing(7));
        app.save(1).await;
        app.at(3000).await;
        // 10 for the pause, then 30, 60, 120, 240, 300 and 300 later; the seventh try succeeds.
        assert_eq!(app.moments(), [10, 40, 100, 220, 460, 760, 1060, 1360]);
        assert!(!app.waits());
    });
}

#[test]
fn a_run_that_succeeds_starts_the_delays_over() {
    run(async {
        let app = App::running().await;
        app.next(failing(2));
        app.save(1).await;
        app.at(200).await;
        assert_eq!(app.moments(), [10, 40, 100]);
        app.forget();
        app.next(failing(1));
        app.save(2).await;
        app.at(300).await;
        assert_eq!(app.moments(), [210, 240]);
    });
}

#[test]
fn a_sign_out_ends_the_retries() {
    run(async {
        let app = App::running().await;
        app.next(failing(2));
        app.save(1).await;
        app.at(45).await;
        app.sign_out().await;
        app.at(2000).await;
        assert_eq!(app.moments(), [10, 40]);
        app.sign_in(ADA).await;
        app.forget();
        app.next(failing(1));
        app.save(2).await;
        app.at(2100).await;
        assert_eq!(app.moments(), [2010, 2040], "the first delay again");
    });
}

#[test]
fn no_retry_runs_while_the_server_is_unreachable() {
    run(async {
        let app = App::running().await;
        app.next(failing(1));
        app.save(1).await;
        app.at(11).await;
        app.reach(Reachability::Unreachable).await;
        app.at(500).await;
        assert_eq!(app.moments(), [10]);
        app.reach(Reachability::Reachable).await;
        assert_eq!(app.moments(), [10, 500]);
    });
}

#[test]
fn nothing_is_sent_before_the_wait_of_a_429() {
    run(async {
        let app = App::running().await;
        app.next([Answer::Throttled(600)]);
        app.save(1).await;
        app.at(20).await;
        // Nothing gets through the wait: no save, no send, no opening, no new transition.
        app.save(2).await;
        app.send_now().await;
        app.opened().await;
        app.shown(AppState::Background).await;
        app.at(100).await;
        app.reach(Reachability::Unreachable).await;
        app.reach(Reachability::Reachable).await;
        app.at(609).await;
        assert_eq!(app.moments(), [10]);
        app.at(610).await;
        assert_eq!(app.moments(), [10, 610]);
        assert!(!app.waits());
    });
}

#[test]
fn a_short_wait_of_a_429_does_not_shorten_the_delay() {
    run(async {
        let app = App::running().await;
        app.next([Answer::Throttled(5)]);
        app.save(1).await;
        app.at(100).await;
        assert_eq!(app.moments(), [10, 40]);
    });
}

// `SYNC-C7`: one run at a time, per (generation, user).

#[test]
fn a_request_while_a_run_is_active_starts_no_second_run_and_one_follows_it() {
    run(async {
        let app = App::running().await;
        let (release, held) = oneshot::channel();
        app.next([Answer::Held(held)]);
        app.save(1).await;
        app.at(10).await;
        app.save(2).await;
        app.send_now().await;
        app.opened().await;
        app.shown(AppState::Background).await;
        app.at(120).await;
        assert_eq!(app.moments(), [10], "one at a time");
        release.send(()).unwrap();
        app.at(121).await;
        assert_eq!(app.moments(), [10, 120]);
        assert_eq!(app.requests()[1].pages, [2], "what was saved during it");
        app.at(900).await;
        assert_eq!(app.moments().len(), 2);
    });
}

#[test]
fn a_save_during_a_run_is_sent_after_its_own_pause() {
    run(async {
        let app = App::running().await;
        let (release, held) = oneshot::channel();
        app.next([Answer::Held(held)]);
        app.save(1).await;
        app.at(12).await;
        app.save(2).await;
        release.send(()).unwrap();
        app.at(100).await;
        assert_eq!(app.moments(), [10, 22]);
    });
}

#[test]
fn a_second_user_gets_a_run_of_their_own_while_the_first_is_cancelled() {
    run(async {
        let app = App::running().await;
        let (_release, held) = oneshot::channel();
        app.next([Answer::Held(held)]);
        app.save(1).await;
        app.at(10).await;
        let first = app.progress.scope();
        app.sign_out().await;
        app.progress.cancel(&first);
        app.sign_in(BOB).await;
        let requests = app.requests();
        assert_eq!(requests.len(), 2);
        assert_eq!(requests[0].user.user(), &user(ADA));
        assert_eq!(requests[1].user.user(), &user(BOB));
        app.save(2).await;
        app.at(30).await;
        assert_eq!(app.requests()[2].pages, [2]);
    });
}

#[test]
fn the_same_user_signing_in_again_is_another_key() {
    run(async {
        let app = App::running().await;
        let (_release, held) = oneshot::channel();
        app.next([Answer::Held(held)]);
        app.save(1).await;
        app.at(10).await;
        let first = app.progress.scope();
        app.sign_out().await;
        app.progress.cancel(&first);
        app.sign_in(ADA).await;
        let requests = app.requests();
        assert_eq!(requests.len(), 2);
        assert_ne!(requests[0].user, requests[1].user);
    });
}

#[test]
fn a_failed_run_is_not_tried_again_in_the_background_and_the_return_begins_again() {
    run(async {
        let app = App::running().await;
        app.next(failing(5));
        app.save(1).await;
        app.at(45).await;
        assert_eq!(app.moments(), [10, 40]);
        app.shown(AppState::Background).await;
        app.forget();
        app.at(5000).await;
        assert!(app.moments().is_empty(), "no retry in the background");
        app.shown(AppState::Foreground).await;
        app.at(5100).await;
        // At once, and then with the delays from the first.
        assert_eq!(app.moments(), [5000, 5030, 5090]);
    });
}

#[test]
fn the_send_of_the_background_that_fails_waits_for_the_return() {
    run(async {
        let app = App::running().await;
        app.next(failing(1));
        app.save(1).await;
        app.at(2).await;
        app.shown(AppState::Background).await;
        app.at(5000).await;
        assert_eq!(app.moments(), [2]);
    });
}

#[test]
fn a_chapter_opened_during_a_run_that_fails_still_gets_its_run() {
    run(async {
        let app = App::running().await;
        let (release, held) = oneshot::channel();
        app.next([Answer::Lost(held)]);
        app.save(1).await;
        app.at(11).await;
        app.opened().await;
        release.send(()).unwrap();
        app.at(12).await;
        assert_eq!(app.moments(), [10, 11]);
    });
}

#[test]
fn a_run_that_panics_counts_as_failed() {
    run(async {
        let app = App::running().await;
        app.next([Answer::Panics]);
        app.save(1).await;
        app.at(100).await;
        assert_eq!(app.moments(), [10, 40]);
        assert!(!app.waits());
    });
}

#[test]
fn what_the_run_of_an_old_session_came_to_says_nothing_of_the_new_one() {
    run(async {
        let app = App::running().await;
        let (release, first) = oneshot::channel();
        let (answer, second) = oneshot::channel();
        app.next([Answer::Lost(first), Answer::Held(second)]);
        app.save(1).await;
        app.at(10).await;
        // Nobody cancels the run of the first user, which the one of the second waits for.
        app.sign_out().await;
        app.sign_in(BOB).await;
        release.send(()).unwrap();
        app.at(11).await;
        assert_eq!(app.requests().len(), 2, "the run of the second user is out");
        app.save(2).await;
        app.send_now().await;
        app.at(100).await;
        answer.send(()).unwrap();
        app.at(101).await;
        // One that follows it with what was saved, and no retry of the failure of the first.
        let pages: Vec<Vec<u32>> = app.requests().into_iter().map(|each| each.pages).collect();
        assert_eq!(pages, [vec![1], vec![], vec![2]]);
    });
}

#[test]
fn a_row_the_server_refused_is_nothing_to_send() {
    run(async {
        let app = App::running().await;
        app.next([Answer::Refuses]);
        app.save(1).await;
        app.at(20).await;
        assert_eq!(app.moments(), [10]);
        app.send_now().await;
        assert_eq!(app.moments(), [10], "it waits for a new save");
    });
}

#[test]
fn a_chapter_opened_goes_before_the_marks_that_are_left() {
    run(async {
        let app = App::running().await;
        app.server.no_batch.store(true, Ordering::SeqCst);
        let (release, held) = oneshot::channel();
        app.next([Answer::Fine, Answer::Held(held)]);
        for number in 1..=3 {
            app.mark(number).await;
        }
        app.at(11).await;
        assert_eq!(app.requests().len(), 2, "the pull and the first mark");
        app.opened().await;
        release.send(()).unwrap();
        app.at(15).await;
        let marks: Vec<bool> = app
            .requests()
            .iter()
            .map(|each| each.pages == [MARK])
            .collect();
        assert_eq!(marks, [false, true, false, true, true]);
    });
}

#[test]
fn dropping_the_triggers_stops_them() {
    run(async {
        let mut app = App::running().await;
        app.save(1).await;
        app.stop();
        app.at(600).await;
        assert!(app.moments().is_empty());
    });
}
