//! The search text: debounce and the race between queries (`BOOK-C3`, `BOOK-G3`).

use std::time::Duration;

use gatuno_browse::domain::{DEBOUNCE, Load, More, Sort};
use gatuno_content::SensitiveContent;

use crate::common::{Harness, debounced, idle, load, open, pass, run, titles};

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

#[test]
fn an_outer_space_shows_in_the_query_and_loads_nothing_again() {
    run(async {
        let harness = open().await;
        harness.screen.search("book 4");
        debounced().await;
        harness.screen.search("book 4 ");
        let state = harness.screen.state();
        assert_eq!(state.query.search, "book 4 ");
        assert_eq!(state.books.len(), 6, "the books stay");
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        debounced().await;
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

/// Runs `act` while the debounce of a search waits: it asks at once for the new text, and the
/// end of the debounce does not ask again.
async fn takes_over_the_debounce(act: impl Fn(&Harness)) {
    let harness = open().await;
    harness.screen.search("book 4");
    pass(TICK).await;
    act(&harness);
    idle().await;
    let searched = |harness: &Harness| -> Vec<Option<String>> {
        let asked = harness.server.requests();
        asked.into_iter().map(|query| query.search).collect()
    };
    let wanted = [None, Some("book 4".to_owned())];
    assert_eq!(searched(&harness), wanted, "asked at once");
    debounced().await;
    assert_eq!(searched(&harness), wanted, "asked once");
    assert_eq!(harness.screen.state().books.len(), 6);
}

#[test]
fn a_refresh_during_the_debounce_takes_it_over() {
    run(takes_over_the_debounce(|harness| harness.screen.refresh()));
}

#[test]
fn a_sort_during_the_debounce_takes_it_over() {
    run(takes_over_the_debounce(|harness| {
        harness.screen.sort(Sort::TitleAscending);
    }));
}

#[test]
fn a_sensitive_content_change_during_the_debounce_takes_it_over() {
    run(takes_over_the_debounce(|harness| {
        let set = harness
            .settings
            .set_sensitive_content(SensitiveContent::Hidden);
        set.expect("value");
    }));
}
