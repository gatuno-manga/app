//! Pages with books the sensitive-content setting hides (`BOOK-C9`, #821): the fake server lists
//! them whatever the filter says, as the real one does in a search.

use std::time::Duration;

use gatuno_browse::domain::{Failure, HIDDEN_RUN, Load, More, Query};
use gatuno_content::{ContentError, SensitiveContent};
use gatuno_core::ErrorCode;

use crate::common::{Harness, idle, load, open_on, pass, run, titles};

const TWO_SECONDS: Duration = Duration::from_secs(2);

fn set(harness: &Harness, value: SensitiveContent) {
    let set = harness.settings.set_sensitive_content(value);
    set.expect("value");
}

/// A screen on a search with the setting off, over `held` books, before its first request. The
/// newest book comes first, so the last numbers are on page 1.
fn searching(held: u32) -> Harness {
    let harness = open_on(Query {
        search: "Book".to_owned(),
        ..Query::default()
    });
    harness.server.hold(held);
    set(&harness, SensitiveContent::Hidden);
    harness
}

/// The titles of the books `first` down to `last`.
fn down(first: u32, last: u32) -> Vec<String> {
    let numbers = (last..=first).rev();
    numbers.map(|each| format!("Book {each:02}")).collect()
}

/// The pages asked for since the reload that the change of the setting made.
fn pages(harness: &Harness) -> Vec<u32> {
    let asked = harness.server.requests();
    let hidden = asked
        .iter()
        .filter(|query| query.sensitive_content == ["Safe"]);
    let pages: Vec<u32> = hidden.map(|query| query.page).collect();
    let start = pages.iter().rposition(|page| *page == 1).unwrap_or(0);
    pages.into_iter().skip(start).collect()
}

#[test]
fn only_the_safe_books_of_a_page_are_listed_and_the_total_stays_the_one_of_the_server() {
    run(async {
        let harness = searching(45);
        harness.server.mark_sensitive(30..=40);
        idle().await;
        let state = harness.screen.state();
        assert_eq!(titles(&state), [down(45, 41), down(29, 26)].concat());
        assert_eq!(state.total, 45);
        assert_eq!(state.load, Load::Ready(More::Available));
        assert_eq!(pages(&harness), [1], "nothing more is asked by itself");
    });
}

#[test]
fn an_appended_page_with_only_hidden_books_is_passed_over() {
    run(async {
        let harness = searching(45);
        harness.server.mark_sensitive(6..=25);
        idle().await;
        harness.screen.load_more();
        idle().await;
        let state = harness.screen.state();
        assert_eq!(titles(&state), [down(45, 26), down(5, 1)].concat());
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        assert_eq!(pages(&harness), [1, 2, 3]);
    });
}

#[test]
fn a_first_page_with_only_hidden_books_stays_loading_until_a_book_comes() {
    run(async {
        let harness = searching(45);
        harness.server.mark_sensitive(26..=45);
        harness.server.slow_for("Book", TWO_SECONDS);
        pass(Duration::from_secs(3)).await;
        assert_eq!(pages(&harness), [1, 2]);
        assert_eq!(load(&harness), Load::Loading, "not an empty list");
        harness.screen.load_more();
        assert_eq!(pages(&harness), [1, 2], "one request at a time");
        pass(TWO_SECONDS).await;
        let state = harness.screen.state();
        assert_eq!(titles(&state), down(25, 6));
        assert_eq!(state.load, Load::Ready(More::Available));
    });
}

#[test]
fn a_long_run_of_hidden_pages_rests_and_load_more_goes_on() {
    run(async {
        let harness = searching(300);
        harness.server.mark_sensitive(61..=300);
        idle().await;
        let state = harness.screen.state();
        assert!(state.books.is_empty());
        assert_eq!(state.load, Load::Ready(More::OnRequest));
        let first: Vec<u32> = (1..=HIDDEN_RUN).collect();
        assert_eq!(pages(&harness), first);
        pass(Duration::from_secs(600)).await;
        assert_eq!(pages(&harness), first, "it rests until it is told");
        harness.screen.load_more();
        assert_eq!(load(&harness), Load::Loading, "no book is listed yet");
        idle().await;
        assert_eq!(load(&harness), Load::Ready(More::OnRequest));
        harness.screen.load_more();
        idle().await;
        let state = harness.screen.state();
        assert_eq!(titles(&state), down(60, 41));
        assert_eq!(state.load, Load::Ready(More::Available));
        assert_eq!(pages(&harness), (1..=13).collect::<Vec<u32>>());
    });
}

#[test]
fn a_list_of_hidden_books_alone_ends_with_the_last_page() {
    run(async {
        let harness = searching(45);
        harness.server.mark_sensitive(1..=45);
        idle().await;
        let state = harness.screen.state();
        assert!(state.books.is_empty());
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        assert_eq!(pages(&harness), [1, 2, 3]);
    });
}

#[test]
fn a_page_whose_only_shown_books_are_listed_already_is_passed_over_too() {
    run(async {
        let harness = searching(60);
        harness.server.mark_sensitive(21..=40);
        idle().await;
        harness.server.add_book();
        harness.screen.load_more();
        idle().await;
        // Page 2 is now the book 41 again and 40 to 22.
        let state = harness.screen.state();
        assert_eq!(titles(&state), [down(60, 41), down(20, 2)].concat());
        assert_eq!(pages(&harness), [1, 2, 3]);
    });
}

#[test]
fn a_failure_on_the_way_to_the_first_book_is_a_failed_list_and_retry_starts_again() {
    run(async {
        let harness = searching(45);
        harness.server.mark_sensitive(26..=45);
        let refused = ContentError::Failed(ErrorCode::ServerError);
        harness.server.fail_once(2, refused);
        idle().await;
        let failure = Failure::Code(ErrorCode::ServerError);
        assert_eq!(load(&harness), Load::Failed(failure));
        harness.screen.retry();
        idle().await;
        assert_eq!(titles(&harness.screen.state()), down(25, 6));
        assert_eq!(pages(&harness), [1, 2]);
    });
}

#[test]
fn a_page_in_flight_when_the_setting_goes_off_shows_no_sensitive_book() {
    run(async {
        let harness = searching(45);
        set(&harness, SensitiveContent::Shown);
        harness.server.mark_sensitive(30..=40);
        idle().await;
        assert_eq!(harness.screen.state().books.len(), 20);
        harness.server.slow_for("Book", TWO_SECONDS);
        harness.screen.refresh();
        pass(Duration::from_secs(1)).await;
        set(&harness, SensitiveContent::Hidden);
        let mut states = harness.screen.watch();
        idle().await;
        for _ in 0..5 {
            let seen = titles(&states.borrow_and_update().clone());
            assert!(!seen.contains(&"Book 35".to_owned()), "{seen:?}");
            pass(Duration::from_secs(1)).await;
        }
        let state = harness.screen.state();
        assert_eq!(titles(&state), [down(45, 41), down(29, 26)].concat());
    });
}

#[test]
fn a_setting_turned_on_during_a_run_starts_again_with_every_book() {
    run(async {
        let harness = searching(45);
        harness.server.mark_sensitive(1..=45);
        harness.server.slow_for("Book", TWO_SECONDS);
        pass(Duration::from_secs(3)).await;
        set(&harness, SensitiveContent::Shown);
        idle().await;
        assert_eq!(load(&harness), Load::Loading);
        pass(TWO_SECONDS).await;
        let state = harness.screen.state();
        assert_eq!(titles(&state), down(45, 26), "nothing is removed");
        assert_eq!(state.load, Load::Ready(More::Available));
    });
}
