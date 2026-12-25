//! The eight sorts (`BOOK-C4`).

use gatuno_browse::domain::{Load, More, Sort};
use gatuno_content::{Order, OrderBy};

use crate::common::{idle, load, open, run, titles};

#[test]
fn the_eight_sorts_are_a_closed_type_that_asks_for_a_field_and_a_direction() {
    let asked: Vec<(OrderBy, Order)> = Sort::ALL.iter().map(|sort| sort.order()).collect();
    assert_eq!(
        asked,
        [
            (OrderBy::CreatedAt, Order::Desc),
            (OrderBy::CreatedAt, Order::Asc),
            (OrderBy::Title, Order::Asc),
            (OrderBy::Title, Order::Desc),
            (OrderBy::UpdatedAt, Order::Desc),
            (OrderBy::UpdatedAt, Order::Asc),
            (OrderBy::Publication, Order::Desc),
            (OrderBy::Publication, Order::Asc),
        ]
    );
    assert_eq!(Sort::default(), Sort::AddedNewest);
}

#[test]
fn changing_the_sort_restarts_from_page_one_and_empties_the_list_at_once() {
    run(async {
        let harness = open().await;
        harness.screen.load_more();
        idle().await;
        harness.screen.sort(Sort::TitleAscending);
        let state = harness.screen.state();
        assert!(state.books.is_empty());
        assert_eq!(state.load, Load::Loading);
        assert_eq!(state.query.sort, Sort::TitleAscending);
        idle().await;
        let state = harness.screen.state();
        assert_eq!(state.books.len(), 20);
        assert_eq!(titles(&state).first().map(String::as_str), Some("Book 01"));
        assert_eq!(state.load, Load::Ready(More::Available));
        let asked = harness.server.requests();
        let last = asked.last().expect("a request");
        assert_eq!(
            (last.page, last.order_by, last.order),
            (1, OrderBy::Title, Order::Asc)
        );
    });
}

#[test]
fn the_same_sort_does_nothing() {
    run(async {
        let harness = open().await;
        harness.screen.sort(Sort::AddedNewest);
        assert_eq!(load(&harness), Load::Ready(More::Available));
        idle().await;
        assert_eq!(harness.server.pages(), [1]);
    });
}

#[test]
fn every_sort_reaches_the_server_as_its_pair() {
    run(async {
        let harness = open().await;
        for sort in Sort::ALL.iter().skip(1) {
            harness.screen.sort(*sort);
            idle().await;
        }
        let asked: Vec<(OrderBy, Order)> = harness
            .server
            .requests()
            .iter()
            .map(|query| (query.order_by, query.order))
            .collect();
        let wanted: Vec<(OrderBy, Order)> = Sort::ALL.iter().map(|sort| sort.order()).collect();
        assert_eq!(asked, wanted);
    });
}
