//! What the list does without the server (`BOOK-O2` to `BOOK-O5`): the races and the order of
//! events, on a fake server. `device` has the same states over a real one.

use std::time::Duration;

use gatuno_browse::domain::{Failure, Load, More, Notice, Query, Reach, Sort, Source, State};
use gatuno_content::{ContentError, Origin, SensitiveContent};
use gatuno_core::{Ask, ErrorCode};

use crate::common::{CATALOGUE, Harness, USER_B, idle, load, open, open_on, pass, run, titles};

/// How many books the device has saved.
const SAVED: u32 = 25;
const TIMED_OUT: ErrorCode = ErrorCode::Transient;

/// The server goes away: the answers come from the saved books. A request that is refused moves
/// the value of `http` before it ends, so the value says it too.
fn cut(harness: &Harness) {
    harness.reach.turn(Reach::Unreachable);
    harness.server.answer_from(Origin::Cache);
    harness.server.hold(SAVED);
}

/// The server is back; `http` has not said so yet.
fn restore(harness: &Harness) {
    harness.server.answer_from(Origin::Server);
    harness.server.hold(CATALOGUE);
}

async fn turn(harness: &Harness, reach: Reach) {
    harness.reach.turn(reach);
    idle().await;
}

/// A list opened with the server away: the first page of the saved books.
async fn open_saved() -> Harness {
    let harness = open_on(Query::default());
    cut(&harness);
    idle().await;
    harness
}

/// The count of the books, the total, the source and the notice.
fn shown(state: &State) -> (usize, u32, Option<Source>, Option<Notice>) {
    (state.books.len(), state.total, state.source, state.notice)
}

fn now(harness: &Harness) -> (usize, u32, Option<Source>, Option<Notice>) {
    shown(&harness.screen.state())
}

const SERVER: Option<Source> = Some(Source::Server);
const CACHE: Option<Source> = Some(Source::Cache);

#[test]
fn going_offline_reloads_nothing_and_pauses_the_paging_until_the_server_is_back() {
    run(async {
        let harness = open().await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        turn(&harness, Reach::Unreachable).await;
        let paused = Some(Notice::PagingPaused);
        assert_eq!(now(&harness), (20, 45, SERVER, paused));
        assert_eq!(load(&harness), Load::Ready(More::Available));
        harness.screen.load_more();
        pass(Duration::from_secs(600)).await;
        assert_eq!(harness.server.pages(), [1], "nothing was asked");
        turn(&harness, Reach::Reachable).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1], "a server list is kept");
        harness.screen.load_more();
        idle().await;
        assert_eq!(now(&harness), (40, 45, SERVER, None));
    });
}

#[test]
fn a_refresh_asks_the_server_and_then_switches_to_the_saved_books() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        turn(&harness, Reach::Unreachable).await;
        cut(&harness);
        harness.server.slow_for("", Duration::from_secs(2));
        harness.screen.refresh();
        assert_eq!(load(&harness), Load::Refreshing);
        let paused = Some(Notice::PagingPaused);
        assert_eq!(now(&harness), (40, 45, SERVER, paused), "kept meanwhile");
        pass(Duration::from_secs(3)).await;
        assert_eq!(harness.server.pages(), [1, 2, 1]);
        assert_eq!(now(&harness), (20, 25, CACHE, Some(Notice::Saved)));
    });
}

#[test]
fn a_refresh_the_server_answers_stays_a_server_list() {
    run(async {
        let harness = open().await;
        turn(&harness, Reach::Unreachable).await;
        harness.screen.refresh();
        idle().await;
        // `http` waits for a stable server before it says so.
        let paused = Some(Notice::PagingPaused);
        assert_eq!(now(&harness), (20, 45, SERVER, paused));
        turn(&harness, Reach::Reachable).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

/// A server list whose page 2 finds what `missed` sets up, and what the list says then.
async fn append_without_the_server(missed: fn(&Harness)) {
    let harness = open().await;
    harness.server.slow_for("", Duration::from_secs(2));
    harness.screen.load_more();
    idle().await;
    missed(&harness);
    pass(Duration::from_secs(3)).await;
    let paused = Some(Notice::PagingPaused);
    assert_eq!(now(&harness), (20, 45, SERVER, paused));
    assert_eq!(load(&harness), Load::Ready(More::Available), "not the end");
    goes_on_later(&harness).await;
}

/// The list is kept on the reconnect, and load more asks for the same page again.
async fn goes_on_later(harness: &Harness) {
    restore(harness);
    turn(harness, Reach::Reachable).await;
    assert_eq!(now(harness), (20, 45, SERVER, None));
    assert_eq!(harness.server.pages(), [1, 2]);
    harness.screen.load_more();
    pass(Duration::from_secs(3)).await;
    assert_eq!(now(harness), (40, 45, SERVER, None));
    assert_eq!(harness.server.pages(), [1, 2, 2]);
}

#[test]
fn a_saved_page_never_continues_nor_ends_a_server_list() {
    run(append_without_the_server(cut));
}

#[test]
fn an_append_with_nothing_saved_pauses_the_server_list_too() {
    run(append_without_the_server(|harness| {
        harness.reach.turn(Reach::Unreachable);
        harness.server.fail_once(2, ContentError::Offline);
    }));
}

/// A request that breaks half way does not say that the server went: the check it starts does, and
/// ends after the answer from the saved books is in.
#[test]
fn an_append_that_breaks_as_the_server_goes_is_judged_when_the_server_was_checked() {
    run(async {
        let harness = open().await;
        harness.server.answer_from(Origin::Cache);
        harness.reach.check();
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2]);
        assert_eq!(load(&harness), Load::LoadingMore, "not known yet");
        turn(&harness, Reach::Unreachable).await;
        assert_eq!(now(&harness).3, Some(Notice::PagingPaused));
        assert_eq!(load(&harness), Load::Ready(More::Available), "not failed");
        restore(&harness);
        turn(&harness, Reach::Reachable).await;
        assert_eq!(harness.server.pages(), [1, 2], "nothing is asked twice");
        harness.screen.load_more();
        idle().await;
        assert_eq!(now(&harness), (40, 45, SERVER, None));
    });
}

#[test]
fn an_append_that_ends_offline_after_the_server_is_back_is_not_paused() {
    run(async {
        let harness = open().await;
        harness.server.slow_for("", Duration::from_secs(2));
        harness.screen.load_more();
        idle().await;
        cut(&harness);
        idle().await;
        assert_eq!(load(&harness), Load::LoadingMore);
        turn(&harness, Reach::Reachable).await;
        pass(Duration::from_secs(3)).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(load(&harness), Load::Ready(More::Available));
        assert_eq!(harness.server.pages(), [1, 2]);
    });
}

#[test]
fn a_page_of_the_server_starts_a_saved_list_again() {
    run(async {
        let harness = open_saved().await;
        assert_eq!(now(&harness), (20, 25, CACHE, Some(Notice::Saved)));
        restore(&harness);
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2, 1]);
        let state = harness.screen.state();
        assert_eq!(
            (state.books.len(), state.total, state.source),
            (20, 45, SERVER)
        );
        assert_eq!(titles(&state).first().map(String::as_str), Some("Book 45"));
        turn(&harness, Reach::Reachable).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1, 2, 1], "loaded already");
    });
}

#[test]
fn the_end_of_the_saved_books_is_not_the_end_of_the_server_list() {
    run(async {
        let harness = open_saved().await;
        harness.screen.load_more();
        idle().await;
        assert_eq!(load(&harness), Load::Ready(More::Exhausted));
        assert_eq!(now(&harness), (25, 25, CACHE, Some(Notice::EndOfSaved)));
        let online = open().await;
        online.screen.load_more();
        idle().await;
        online.screen.load_more();
        idle().await;
        assert_eq!(load(&online), Load::Ready(More::Exhausted));
        assert_eq!(now(&online), (45, 45, SERVER, None));
        turn(&online, Reach::Unreachable).await;
        assert_eq!(now(&online).3, Some(Notice::PagingPaused));
    });
}

#[test]
fn no_match_is_told_apart_by_who_says_it() {
    run(async {
        let nothing = Query {
            search: "Zebra".to_owned(),
            ..Query::default()
        };
        let harness = open_on(nothing);
        idle().await;
        assert_eq!(now(&harness), (0, 0, SERVER, None));
        turn(&harness, Reach::Unreachable).await;
        assert_eq!(now(&harness).3, None, "there is no list to page");
        cut(&harness);
        harness.screen.refresh();
        idle().await;
        assert_eq!(now(&harness), (0, 0, CACHE, Some(Notice::NoMatch)));
        assert_eq!(load(&harness), Load::Ready(More::Exhausted));
    });
}

#[test]
fn nothing_saved_stays_on_screen_while_retry_runs() {
    run(async {
        let harness = open_on(Query::default());
        harness.server.fail_once(1, ContentError::Offline);
        harness.reach.turn(Reach::Unreachable);
        idle().await;
        let offline = Load::Failed(Failure::Offline);
        assert_eq!(load(&harness), offline);
        assert_eq!(now(&harness), (0, 0, None, Some(Notice::NothingSaved)));
        harness.server.slow_for("", Duration::from_secs(2));
        harness.server.fail_once(1, ContentError::Offline);
        harness.screen.retry();
        idle().await;
        assert_eq!(load(&harness), Load::Loading);
        assert_eq!(now(&harness).3, Some(Notice::NothingSaved), "busy");
        pass(Duration::from_secs(3)).await;
        assert_eq!(load(&harness), offline);
        harness.screen.retry();
        pass(Duration::from_secs(3)).await;
        turn(&harness, Reach::Reachable).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
    });
}

#[test]
fn a_new_query_takes_the_notice_away_until_its_answer() {
    run(async {
        let harness = open_saved().await;
        harness.server.slow_for("", Duration::from_secs(2));
        harness.screen.sort(Sort::TitleAscending);
        assert_eq!(now(&harness), (0, 0, None, None));
        pass(Duration::from_secs(3)).await;
        assert_eq!(now(&harness), (20, 25, CACHE, Some(Notice::Saved)));
    });
}

#[test]
fn a_reconnect_reloads_saved_books_from_page_one_once() {
    run(async {
        let harness = open_saved().await;
        harness.screen.load_more();
        idle().await;
        restore(&harness);
        harness.server.slow_for("", Duration::from_secs(2));
        turn(&harness, Reach::Reachable).await;
        assert_eq!(load(&harness), Load::Refreshing);
        assert_eq!(
            now(&harness),
            (25, 25, CACHE, Some(Notice::EndOfSaved)),
            "kept"
        );
        pass(Duration::from_secs(600)).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1, 2, 1]);
    });
}

#[test]
fn a_reconnect_reloads_an_empty_offline_list() {
    run(async {
        for saved in [Ok(()), Err(ContentError::Offline)] {
            let harness = open_on(Query::default());
            harness.server.answer_from(Origin::Cache);
            harness.server.hold(0);
            if let Err(error) = saved {
                harness.server.fail_once(1, error);
            }
            turn(&harness, Reach::Unreachable).await;
            assert!(harness.screen.state().books.is_empty());
            restore(&harness);
            turn(&harness, Reach::Reachable).await;
            assert_eq!(now(&harness), (20, 45, SERVER, None));
            assert_eq!(harness.server.pages(), [1, 1]);
        }
    });
}

#[test]
fn a_reconnect_during_an_append_to_saved_books_drops_it_and_reloads() {
    run(async {
        let harness = open_saved().await;
        harness.server.slow_for("", Duration::from_secs(2));
        harness.screen.load_more();
        idle().await;
        turn(&harness, Reach::Reachable).await;
        restore(&harness);
        pass(Duration::from_secs(5)).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1, 2, 1]);
    });
}

#[test]
fn a_first_page_that_ends_without_the_server_after_a_reconnect_is_asked_for_again() {
    run(async {
        let harness = open_on(Query::default());
        harness.server.slow_for("", Duration::from_secs(2));
        cut(&harness);
        turn(&harness, Reach::Unreachable).await;
        turn(&harness, Reach::Reachable).await;
        assert_eq!(harness.server.pages(), [1], "one is running");
        // The first answer comes from the cache, and the server is back for the second.
        pass(Duration::from_millis(2100)).await;
        assert_eq!(harness.server.pages(), [1, 1]);
        restore(&harness);
        pass(Duration::from_secs(600)).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

#[test]
fn a_first_page_the_server_answered_is_not_asked_for_again_on_the_reconnect() {
    run(async {
        let harness = open_on(Query::default());
        harness.server.slow_for("", Duration::from_secs(2));
        turn(&harness, Reach::Unreachable).await;
        turn(&harness, Reach::Reachable).await;
        pass(Duration::from_secs(600)).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        assert_eq!(harness.server.pages(), [1]);
    });
}

/// The server goes away and comes back.
async fn outage(harness: &Harness) {
    turn(harness, Reach::Unreachable).await;
    turn(harness, Reach::Reachable).await;
}

#[test]
fn a_first_page_that_timed_out_is_asked_for_once_more_after_an_outage() {
    run(async {
        let harness = open_on(Query::default());
        harness.server.fail_once(1, ContentError::Failed(TIMED_OUT));
        idle().await;
        assert_eq!(load(&harness), Load::Failed(Failure::Code(TIMED_OUT)));
        assert_eq!(now(&harness), (0, 0, None, None));
        pass(Duration::from_secs(600)).await;
        assert_eq!(harness.server.pages(), [1], "nothing repeats it by itself");
        outage(&harness).await;
        assert_eq!(now(&harness), (20, 45, SERVER, None));
        outage(&harness).await;
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

#[test]
fn an_error_of_the_server_is_never_repeated_by_a_reconnect() {
    run(async {
        let failure = ContentError::Failed(ErrorCode::ServerError);
        let first = open_on(Query::default());
        first.server.fail_once(1, failure);
        idle().await;
        outage(&first).await;
        assert_eq!(first.server.pages(), [1]);
        let later = open().await;
        later.server.fail_once(2, failure);
        later.screen.load_more();
        idle().await;
        outage(&later).await;
        assert_eq!(later.server.pages(), [1, 2]);
    });
}

#[test]
fn a_page_that_times_out_on_a_server_that_is_there_is_a_failed_append() {
    run(async {
        let failed = Load::AppendFailed(Failure::Code(TIMED_OUT));
        for saved in [Origin::Cache, Origin::Server] {
            let harness = open().await;
            // Page 2 is saved, or it is not.
            harness.server.answer_from(saved);
            if saved == Origin::Server {
                let error = ContentError::Failed(TIMED_OUT);
                harness.server.fail_once(2, error);
            }
            harness.screen.load_more();
            idle().await;
            assert_eq!(load(&harness), failed);
            assert_eq!(now(&harness), (20, 45, SERVER, None), "not paused");
            harness.server.answer_from(Origin::Server);
            harness.screen.retry();
            idle().await;
            assert_eq!(now(&harness), (40, 45, SERVER, None));
        }
    });
}

#[test]
fn an_append_that_timed_out_is_asked_for_once_more_after_an_outage() {
    run(async {
        let harness = open().await;
        let error = ContentError::Failed(TIMED_OUT);
        harness.server.fail_once(2, error);
        harness.screen.load_more();
        idle().await;
        // The check of the server that the timeout started finds it away.
        turn(&harness, Reach::Unreachable).await;
        assert_eq!(now(&harness).3, Some(Notice::PagingPaused));
        turn(&harness, Reach::Reachable).await;
        assert_eq!(now(&harness), (40, 45, SERVER, None));
        outage(&harness).await;
        assert_eq!(harness.server.pages(), [1, 2, 2]);
    });
}

#[test]
fn a_run_of_hidden_pages_that_times_out_fails_and_does_not_start_over() {
    run(async {
        let harness = open_on(Query::default());
        let hidden = harness
            .settings
            .set_sensitive_content(SensitiveContent::Hidden);
        hidden.expect("value");
        harness.server.mark_sensitive(26..=45);
        let error = ContentError::Failed(TIMED_OUT);
        harness.server.fail_once(2, error);
        idle().await;
        assert_eq!(load(&harness), Load::Failed(Failure::Code(TIMED_OUT)));
        pass(Duration::from_secs(600)).await;
        assert!(harness.server.pages().ends_with(&[1, 2]));
    });
}

#[test]
fn only_what_the_user_asks_for_goes_to_a_server_known_to_be_away() {
    run(async {
        let harness = open_saved().await;
        harness.screen.load_more();
        idle().await;
        harness.screen.sort(Sort::TitleAscending);
        idle().await;
        assert_eq!(harness.server.asks(), [Ask::Saved; 3]);
        harness.screen.refresh();
        idle().await;
        harness.screen.sort(Sort::TitleDescending);
        idle().await;
        let last = harness.server.asks().split_off(3);
        assert_eq!(last, [Ask::Server, Ask::Saved]);
        // A page of the server is the only one that can continue its list.
        let online = open().await;
        online.screen.load_more();
        idle().await;
        assert_eq!(online.server.asks(), [Ask::Saved, Ask::Server]);
    });
}

#[test]
fn a_server_list_of_hidden_books_alone_gives_way_to_the_saved_ones() {
    run(async {
        let harness = open_on(Query::default());
        let hidden = harness
            .settings
            .set_sensitive_content(SensitiveContent::Hidden);
        hidden.expect("value");
        idle().await;
        harness.server.mark_sensitive(26..=45);
        harness.server.slow_for("", Duration::from_secs(2));
        harness.screen.refresh();
        pass(Duration::from_millis(2100)).await;
        assert_eq!(load(&harness), Load::Loading, "page 1 had nothing to show");
        cut(&harness);
        for _ in 0..3 {
            pass(Duration::from_millis(2100)).await;
        }
        assert_eq!(now(&harness), (20, 25, CACHE, Some(Notice::Saved)));
        let asked = harness.server.pages();
        assert!(asked.ends_with(&[1, 2, 1]), "{asked:?}");
    });
}

#[test]
fn a_change_of_user_offline_starts_with_no_word_of_the_old_list() {
    run(async {
        let harness = open().await;
        turn(&harness, Reach::Unreachable).await;
        harness.server.slow_for("", Duration::from_secs(2));
        harness.server.fail_once(1, ContentError::Offline);
        harness.scope.move_to(2, Some(USER_B));
        idle().await;
        assert_eq!(now(&harness), (0, 0, None, None));
        pass(Duration::from_secs(3)).await;
        assert_eq!(now(&harness).3, Some(Notice::NothingSaved));
    });
}

#[test]
fn a_closed_screen_does_not_follow_the_reachability() {
    run(async {
        let harness = open_saved().await;
        harness.screen.close();
        restore(&harness);
        turn(&harness, Reach::Reachable).await;
        assert_eq!(harness.server.pages(), [1]);
        assert_eq!(now(&harness), (20, 25, CACHE, Some(Notice::Saved)));
    });
}

/// A throttled server (#973): the saved books, which are not offline ones, and no loop.
#[test]
fn saved_books_of_a_throttled_server_are_said_to_be_saved_and_nothing_asks_again() {
    run(async {
        let harness = open_on(Query::default());
        harness.server.answer_from(Origin::Limited);
        harness.server.hold(SAVED);
        idle().await;
        let saved = Some(Notice::Saved);
        assert_eq!(now(&harness), (20, SAVED, CACHE, saved));
        pass(Duration::from_secs(600)).await;
        assert_eq!(harness.server.pages(), [1]);
        harness.screen.load_more();
        idle().await;
        assert_eq!(now(&harness).0, 25);
    });
}
