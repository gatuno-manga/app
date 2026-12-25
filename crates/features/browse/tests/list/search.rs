//! The search text: debounce and the race between queries (`BOOK-C3`, `BOOK-G3`).

use std::time::Duration;

use gatuno_browse::domain::{DEBOUNCE, Load, More};

use crate::common::{debounced, idle, load, open, pass, run, titles};

const TICK: Duration = Duration::from_millis(100);

#[test]
fn fast_typing_sends_one_request_after_a_pause() {
    run(async {
        let harness = open().await;
        for text in ["b", "bo", "boo", "book 4"] {
            harness.screen.search(text);
            pass(TICK).await;
        }
        assert_eq!(
            harness.server.pages(),
            [1],
            "nothing was asked while typing"
        );
        debounced().await;
        let asked = harness.server.requests();
        assert_eq!(asked.len(), 2);
        assert_eq!(
            asked.last().and_then(|query| query.search.as_deref()),
            Some("book 4")
        );
        assert_eq!(harness.screen.state().books.len(), 6);
    });
}

#[test]
fn the_query_and_an_empty_list_show_at_once() {
    run(async {
        let harness = open().await;
        harness.screen.search("zzz");
        let state = harness.screen.state();
        assert_eq!(state.query.search, "zzz");
        assert!(state.books.is_empty());
        assert_eq!(state.load, Load::Loading);
        debounced().await;
        let state = harness.screen.state();
        assert!(state.books.is_empty());
        assert_eq!(state.total, 0);
        assert_eq!(state.load, Load::Ready(More::Exhausted));
    });
}

#[test]
fn the_search_waits_the_whole_debounce() {
    run(async {
        let harness = open().await;
        harness.screen.search("book 1");
        pass(DEBOUNCE.saturating_sub(Duration::from_millis(5))).await;
        assert_eq!(harness.server.pages(), [1]);
        pass(Duration::from_millis(10)).await;
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

#[test]
fn an_answer_to_an_older_query_never_replaces_a_newer_one() {
    run(async {
        let harness = open().await;
        harness.server.slow_for("book 1", Duration::from_secs(10));
        harness.screen.search("book 1");
        debounced().await;
        harness.screen.search("book 2");
        debounced().await;
        let newer = titles(&harness.screen.state());
        assert!(newer.iter().all(|title| title.starts_with("Book 2")));
        pass(Duration::from_secs(20)).await;
        assert_eq!(titles(&harness.screen.state()), newer);
        assert_eq!(harness.screen.state().query.search, "book 2");
        assert_eq!(load(&harness), Load::Ready(More::Exhausted));
    });
}

#[test]
fn a_request_for_the_old_text_is_dropped_when_the_text_changes_again() {
    run(async {
        let harness = open().await;
        harness.server.slow_for("book 3", Duration::from_secs(10));
        harness.screen.search("book 3");
        debounced().await;
        harness.screen.search("");
        assert_eq!(harness.screen.state().load, Load::Loading);
        debounced().await;
        pass(Duration::from_secs(20)).await;
        let state = harness.screen.state();
        assert_eq!(state.query.search, "");
        assert_eq!(state.books.len(), 20);
    });
}

#[test]
fn the_same_text_does_nothing_and_spaces_are_not_searched() {
    run(async {
        let harness = open().await;
        harness.screen.search("");
        debounced().await;
        assert_eq!(harness.server.pages(), [1]);
        harness.screen.search("  book 7  ");
        debounced().await;
        let asked = harness.server.requests();
        assert_eq!(
            asked.last().and_then(|query| query.search.as_deref()),
            Some("book 7")
        );
        harness.screen.search("   ");
        debounced().await;
        let asked = harness.server.requests();
        assert_eq!(asked.last().and_then(|query| query.search.as_deref()), None);
        idle().await;
    });
}
