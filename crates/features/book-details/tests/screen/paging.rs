//! The chapter list by cursor (`BOOK-C14`), the order switch, and the typed failures
//! (`BOOK-R3`, `BOOK-G5`).

use gatuno_book_details::domain::{Failure, Paging, Source, State};
use gatuno_content::Order;
use gatuno_core::BookId;
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;

use super::common::{
    GONE, Setup, akira, chapter, details_where, idle, ids, list_requests, loaded, paged, rig,
    rig_with, run, same, serve, until,
};

#[test]
fn load_more_appends_the_next_page_and_the_end_is_the_servers_word() {
    run(load_more_run());
}

async fn load_more_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    same(loaded(&screen).await.paging, Paging::More);
    screen.load_more();
    let details = details_where(&screen, paged(Paging::End)).await;
    same(ids(&details), vec![chapter(1), chapter(2), chapter(3)]);
    let asked = list_requests(&rig.api).await;
    screen.load_more();
    idle().await;
    same(list_requests(&rig.api).await, asked);
}

#[test]
fn switching_the_order_fetches_again_from_the_start() {
    run(switch_order_run());
}

fn descending_and_more(details: &gatuno_book_details::domain::Details) -> bool {
    details.order == Order::Desc && details.paging == Paging::More
}

async fn switch_order_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.load_more();
    details_where(&screen, paged(Paging::End)).await;
    let asked = list_requests(&rig.api).await;
    screen.set_order(Order::Desc);
    let details = details_where(&screen, descending_and_more).await;
    same(ids(&details), vec![chapter(3), chapter(2)]);
    same(list_requests(&rig.api).await, asked.saturating_add(1));
    screen.set_order(Order::Desc);
    screen.load_more();
    let details = details_where(&screen, paged(Paging::End)).await;
    same(ids(&details), vec![chapter(3), chapter(2), chapter(1)]);
}

#[test]
fn an_unknown_book_is_a_typed_not_found_and_retry_asks_again() {
    run(not_found_run());
}

async fn not_found_run() {
    let rig = rig().await;
    let screen = rig.details.open(BookId::new(GONE).expect("id"));
    let failed = until(&screen, |state| matches!(state, State::Failed(_))).await;
    same(failed, State::Failed(Failure::NotFound));
    let route = format!("/books/{GONE}");
    let body =
        serde_json::json!({"data": {"id": GONE, "title": "Gone"}, "meta": null, "links": null});
    let answer = ResponseTemplate::new(200).set_body_json(&body);
    serve(&rig.api, &route, answer).await;
    screen.retry();
    let details = details_where(&screen, |details| details.book.title == "Gone").await;
    same(details.book_source, Source::Server);
}

fn failed(details: &gatuno_book_details::domain::Details) -> bool {
    matches!(details.paging, Paging::Failed(_))
}

#[test]
fn a_page_that_fails_is_typed_and_retry_fetches_the_list_from_the_start() {
    run(failed_page_run());
}

async fn failed_page_run() {
    let rig = rig_with(Setup::SecondPageMissesOnce).await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.load_more();
    let missed = details_where(&screen, failed).await;
    same(missed.paging, Paging::Failed(Failure::NotFound));
    same(ids(&missed), vec![chapter(1), chapter(2)]);
    screen.retry();
    let again = details_where(&screen, paged(Paging::More)).await;
    same(ids(&again), vec![chapter(1), chapter(2)]);
    screen.load_more();
    let whole = details_where(&screen, paged(Paging::End)).await;
    same(ids(&whole), vec![chapter(1), chapter(2), chapter(3)]);
}

#[test]
fn a_shifted_list_does_not_repeat_a_row() {
    run(shifted_run());
}

async fn shifted_run() {
    let rig = rig_with(Setup::SecondPageRepeats).await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.load_more();
    let whole = details_where(&screen, paged(Paging::End)).await;
    same(ids(&whole), vec![chapter(1), chapter(2), chapter(3)]);
}

#[test]
fn a_page_with_nothing_new_is_followed_by_the_next_one() {
    run(old_page_run());
}

async fn old_page_run() {
    let rig = rig_with(Setup::SecondPageIsOld).await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.load_more();
    let whole = details_where(&screen, paged(Paging::End)).await;
    same(ids(&whole), vec![chapter(1), chapter(2), chapter(3)]);
}

#[test]
fn a_page_that_names_itself_as_the_next_is_not_asked_for_again() {
    run(looping_page_run());
}

/// Waits for a request of the list. The state while it runs is no sign: a quick answer can hide it.
async fn asked_since(api: &HttpMock, before: usize) {
    while list_requests(api).await == before {
        idle().await;
    }
}

async fn looping_page_run() {
    let rig = rig_with(Setup::SecondPageLoops).await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let before = list_requests(&rig.api).await;
    screen.load_more();
    asked_since(&rig.api, before).await;
    let _back = details_where(&screen, paged(Paging::More)).await;
    idle().await;
    let asked = list_requests(&rig.api).await.saturating_sub(before);
    same(asked, 1);
}
