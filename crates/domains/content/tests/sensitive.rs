//! The sensitive-content rule (`BOOK-C9`): with the value of `preferences` at hidden, every list
//! asks for `Safe` books only, from the server and from the cache, whatever the caller's filter
//! says; a change of the value is watchable; continue reading and a book opened by id are exempt.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{ListQuery, Origin, SensitiveContent};
use gatuno_testkit::block_on;

use common::{
    AKIRA, BERSERK, book_id, closed_port, details_json, fixture, get, requests, serve,
    server_with_books, settings, started_with, store, taken,
};

fn asking(names: &[&str]) -> ListQuery {
    ListQuery {
        sensitive_content: names.iter().map(|name| (*name).to_owned()).collect(),
        ..ListQuery::default()
    }
}

/// The `sensitiveContent` parameters of the one `GET /books` the server got.
async fn sent(api: &gatuno_testkit::HttpMock) -> Vec<String> {
    let seen = requests(api, "/books").await;
    let last = seen.last().expect("a request");
    last.url
        .query_pairs()
        .filter(|(key, _)| key == "sensitiveContent")
        .map(|(_, value)| value.into_owned())
        .collect()
}

#[test]
fn hidden_a_server_list_asks_for_safe_whatever_the_filter_says() {
    let ran = block_on(async {
        let api = server_with_books().await;
        let database = store();
        let content = started_with(&api.uri(), &database, &settings(SensitiveContent::Hidden));
        let violent = content.books(&asking(&["Violence"])).await.expect("page");
        let first = sent(&api).await;
        content.books(&ListQuery::default()).await.expect("page");
        let second = sent(&api).await;
        (violent.origin, first, second)
    })
    .expect("runtime");
    assert_eq!(ran.0, Origin::Server);
    assert_eq!(ran.1, ["Safe"]);
    assert_eq!(ran.2, ["Safe"]);
}

#[test]
fn shown_the_filter_of_the_caller_goes_through() {
    let sent_names = block_on(async {
        let api = server_with_books().await;
        let content = started_with(&api.uri(), &store(), &settings(SensitiveContent::Shown));
        content.books(&asking(&["Violence"])).await.expect("page");
        let with = sent(&api).await;
        content.books(&ListQuery::default()).await.expect("page");
        (with, sent(&api).await)
    })
    .expect("runtime");
    assert_eq!(sent_names.0, ["Violence"]);
    assert!(sent_names.1.is_empty());
}

/// A list cached with the violent book in it, then read offline while hidden with `asked`.
async fn offline_hidden(asked: &[&str]) -> (Vec<String>, Origin) {
    let api = server_with_books().await;
    let database = store();
    let shown = settings(SensitiveContent::Shown);
    let all = started_with(&api.uri(), &database, &shown);
    all.books(&ListQuery::default()).await.expect("page");
    shown
        .set_sensitive_content(SensitiveContent::Hidden)
        .expect("value");
    let offline = started_with(&closed_port(), &database, &shown);
    let page = offline.books(&asking(asked)).await.expect("page");
    let books = page.value.books.iter();
    (books.map(|book| book.title.clone()).collect(), page.origin)
}

#[test]
fn hidden_a_cached_list_holds_only_safe_books() {
    let (titles, origin) = block_on(offline_hidden(&["Violence"])).expect("runtime");
    assert_eq!(origin, Origin::Cache);
    assert_eq!(titles, ["Akira", "Claymore"]);
}

#[test]
fn a_change_of_the_value_is_watchable_and_changes_the_next_list() {
    block_on(async {
        let api = server_with_books().await;
        let preferences = settings(SensitiveContent::Hidden);
        let content = started_with(&api.uri(), &store(), &preferences);
        let mut watch = content.sensitive_content();
        assert_eq!(watch.current(), SensitiveContent::Hidden);
        preferences
            .set_sensitive_content(SensitiveContent::Shown)
            .expect("value");
        assert_eq!(watch.changed().await, Some(SensitiveContent::Shown));
        content.books(&asking(&["Violence"])).await.expect("page");
        assert_eq!(sent(&api).await, ["Violence"]);
    })
    .expect("runtime");
}

#[test]
fn continue_reading_and_a_book_opened_by_id_are_exempt() {
    block_on(async {
        let api = server_with_books().await;
        let database = store();
        let shown = settings(SensitiveContent::Shown);
        let all = started_with(&api.uri(), &database, &shown);
        all.books(&ListQuery::default()).await.expect("page");
        shown
            .set_sensitive_content(SensitiveContent::Hidden)
            .expect("value");
        // The read API of continue reading: a violent cached book comes back while hidden.
        let content = started_with(&closed_port(), &database, &shown);
        let berserk = content.book(&book_id(BERSERK)).expect("cache");
        assert_eq!(berserk.map(|book| book.title), Some("Berserk".to_owned()));
        assert!(content.book(&book_id(AKIRA)).expect("cache").is_some());
    })
    .expect("runtime");
}

#[test]
fn a_book_opened_by_id_is_exempt_while_hidden() {
    let found = block_on(async {
        let api = server_with_books().await;
        let berserk = fixture(BERSERK, "Berserk", ("manga", 1989, &["violence"]));
        let route = get(&format!("/books/{BERSERK}"));
        serve(&api, route, taken(&details_json(&berserk))).await;
        let content = started_with(&api.uri(), &store(), &settings(SensitiveContent::Hidden));
        content
            .book_details(&book_id(BERSERK))
            .await
            .expect("book")
            .value
            .title
    })
    .expect("runtime");
    assert_eq!(found, "Berserk");
}
