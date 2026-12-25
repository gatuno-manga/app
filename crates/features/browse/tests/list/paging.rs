//! Pagination by page number (`BOOK-C1`, `BOOK-C2`).

use gatuno_browse::domain::{Failure, Load, More, PAGE_SIZE};
use gatuno_content::{ContentError, Origin};
use gatuno_content::{Order, OrderBy};
use gatuno_core::ErrorCode;

use gatuno_browse::domain::Query;

use crate::common::{CATALOGUE, idle, load, open, run, titles};

#[test]
fn the_first_state_is_loading_and_the_first_page_has_twenty_newest_first() {
    run(async {
        let harness = crate::common::open_on(Query::default());
        assert_eq!(harness.screen.state().load, Load::Loading);
        idle().await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 20);
        assert_eq!(titles(&state).first().map(String::as_str), Some("Book 45"));
        assert_eq!(state.total, CATALOGUE);
        assert_eq!(state.load, Load::Ready(More::Available));
        let asked = harness.server.requests();
        let first = asked.first().expect("a request");
        assert_eq!((first.page, first.limit), (1, PAGE_SIZE));
        assert_eq!(
            (first.order_by, first.order),
            (OrderBy::CreatedAt, Order::Desc)
        );
    });
}

#[test]
fn load_more_appends_the_next_page_until_the_last() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        assert_eq!(load(&harness), Load::LoadingMore);
        idle().await;
        assert_eq!(harness.screen.state().books.len(), 40);
        harness.screen.load_more();
        idle().await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 45);
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2, 3]);
        let mut seen = titles(&state);
        seen.dedup();
        assert_eq!(seen.len(), 45);
    });
}

#[test]
fn load_more_does_nothing_while_a_page_loads() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2]);
    });
}

#[test]
fn a_failed_append_keeps_the_books_and_is_not_retried_on_its_own() {
    run(async {
        let harness = open().await;
        harness
            .server
            .fail_once(2, ContentError::Failed(ErrorCode::ServerError));
        harness.screen.load_more();
        idle().await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 20);
        assert_eq!(
            state.load,
            Load::AppendFailed(Failure::Code(ErrorCode::ServerError))
        );
        crate::common::pass(std::time::Duration::from_secs(600)).await;
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2]);
        harness.screen.retry();
        idle().await;
        assert_eq!(harness.server.pages(), [1, 2, 2]);
        assert_eq!(harness.screen.state().books.len(), 40);
    });
}

#[test]
fn a_failed_first_page_is_a_typed_failure_and_retry_loads_it_again() {
    run(async {
        let harness = crate::common::open_on(Query::default());
        harness.server.fail_once(1, ContentError::Offline);
        idle().await;
        assert_eq!(load(&harness), Load::Failed(Failure::Offline));
        harness.screen.retry();
        idle().await;
        assert_eq!(load(&harness), Load::Ready(More::Available));
        assert_eq!(harness.server.pages(), [1, 1]);
    });
}

#[test]
fn retry_does_nothing_when_nothing_failed() {
    run(async {
        let harness = open().await;
        harness.screen.retry();
        idle().await;
        assert_eq!(harness.server.pages(), [1]);
    });
}

#[test]
fn an_answer_from_the_cache_is_a_list_like_any_other() {
    run(async {
        let harness = crate::common::open_on(Query::default());
        harness.server.answer_from(Origin::Cache);
        idle().await;
        harness.screen.load_more();
        idle().await;
        assert_eq!(harness.screen.state().books.len(), 40);
    });
}

#[test]
fn a_late_subscriber_gets_the_current_state() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        let late = harness.screen.watch();
        assert_eq!(late.borrow().books.len(), 40);
        assert_eq!(*late.borrow(), harness.screen.state());
    });
}

#[test]
fn a_book_that_moved_down_a_page_is_not_listed_twice() {
    run(async {
        let harness = open().await;
        harness.server.add_book();
        harness.screen.load_more();
        idle().await;
        let state = harness.screen.state();
        let wanted: Vec<String> = (7..=45)
            .rev()
            .map(|each| format!("Book {each:02}"))
            .collect();
        assert_eq!(titles(&state), wanted, "book 26 came with both pages");
        assert_eq!(state.total, CATALOGUE.saturating_add(1));
        assert_eq!(state.load, Load::Ready(More::Available));
    });
}

#[test]
fn a_book_the_server_lists_twice_is_listed_once_in_a_page_and_across_two() {
    run(async {
        let harness = open().await;
        // In page 1, then as the last of page 1 and the first of page 2.
        for number in [40, 26] {
            harness.server.list_twice(number);
            harness.screen.refresh();
            idle().await;
            harness.screen.load_more();
            idle().await;
            let listed = titles(&harness.screen.state());
            let name = format!("Book {number}");
            assert_eq!(listed.iter().filter(|title| **title == name).count(), 1);
            assert_eq!(listed.len(), 39);
        }
    });
}
