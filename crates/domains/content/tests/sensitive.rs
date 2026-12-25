//! The sensitive-content rule (`BOOK-C9`): with the value of `preferences` at hidden, every list
//! asks for `Safe` books only, from the server and from the cache, whatever the caller's filter
//! says; an answer that has others anyway, as a search does (gatuno-manga/api#138), is cleaned of
//! them; a change of the value is watchable; continue reading and a book opened by id are exempt.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::time::Duration;

use gatuno_content::{ListQuery, Origin, SensitiveContent};
use gatuno_testkit::block_on;
use serde_json::{Value, json};

use common::{
    AKIRA, BERSERK, CLAYMORE, book_id, closed_port, details_json, fixture, get, page_json,
    requests, serve, server_with_books, settings, started_with, store, taken, without_relations,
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

/// Books that show what "safe" means: no class at all. A class called "Safe", one of weight 0 and
/// one with no name are classes, and the last book came without its relations.
fn borderline() -> Vec<Value> {
    let mut bare = without_relations();
    bare["title"] = json!("Unknown");
    let mixed = json!([{"id": "s", "name": "safe"}, {"id": "g", "name": "GORE"}]);
    vec![
        classed(11, "Classless", json!([])),
        classed(12, "Named Safe", json!([{"id": "s", "name": "Safe"}])),
        classed(
            13,
            "Weightless",
            json!([{"id": "e", "name": "Ecchi", "weight": 0}]),
        ),
        classed(14, "Nameless", json!([{"id": "n", "name": null}])),
        classed(15, "Both", mixed),
        bare,
    ]
}

/// A book whose classes are the JSON `classes`.
fn classed(number: u32, title: &str, classes: Value) -> Value {
    let book = format!("123e4567-e89b-12d3-a456-{number:012}");
    let mut book = fixture(&book, title, ("manga", 1988, &[]));
    book["sensitiveContent"] = classes;
    book
}

fn searching(text: &str) -> ListQuery {
    ListQuery {
        search: Some(text.to_owned()),
        ..asking(&["Violence"])
    }
}

fn names(page: &gatuno_content::BookPage) -> Vec<String> {
    page.books.iter().map(|book| book.title.clone()).collect()
}

#[test]
fn hidden_the_server_and_the_cache_agree_on_what_is_safe() {
    let (online, offline) = block_on(async {
        let api = common::server().await;
        serve(&api, get("/books"), taken(&page_json(&borderline(), 6))).await;
        let (database, hidden) = (store(), settings(SensitiveContent::Hidden));
        let all = ListQuery::default();
        let online = started_with(&api.uri(), &database, &hidden);
        let online = online.books(&all).await.expect("page");
        let offline = started_with(&closed_port(), &database, &hidden);
        (online, offline.books(&all).await.expect("page"))
    })
    .expect("runtime");
    assert_eq!(
        (online.origin, offline.origin),
        (Origin::Server, Origin::Cache)
    );
    assert_eq!(names(&online.value), ["Classless"]);
    assert_eq!(names(&offline.value), ["Classless"]);
    assert_eq!((online.value.hidden, offline.value.hidden), (5, 0));
    assert_eq!((online.value.total, offline.value.total), (6, 1));
}

#[test]
fn hidden_a_search_that_ignores_the_filter_shows_only_safe_books() {
    let (hidden, offline, shown) = block_on(async {
        let api = server_with_books().await;
        let (database, value) = (store(), settings(SensitiveContent::Hidden));
        let content = started_with(&api.uri(), &database, &value);
        let hidden = content.books(&searching("e")).await.expect("page").value;
        let device = started_with(&closed_port(), &database, &value);
        let offline = device.books(&searching("e")).await.expect("page").value;
        value
            .set_sensitive_content(SensitiveContent::Shown)
            .expect("value");
        let shown = content.books(&searching("e")).await.expect("page").value;
        (hidden, offline, shown)
    })
    .expect("runtime");
    assert_eq!(names(&hidden), ["Akira", "Claymore"]);
    assert_eq!((hidden.hidden, hidden.total), (1, 3));
    assert_eq!(names(&offline), ["Claymore"], "the cache does search");
    assert_eq!(names(&shown), ["Akira", "Berserk", "Claymore"]);
    assert_eq!(shown.hidden, 0);
}

#[test]
fn a_page_the_rule_empties_says_how_many_it_hid() {
    let page = block_on(async {
        let api = common::server().await;
        let gore = [
            fixture(BERSERK, "Berserk", ("manga", 1989, &["Gore"])),
            fixture(CLAYMORE, "Claymore", ("manga", 2001, &["Ecchi"])),
        ];
        let body = json!({"data": gore, "metadata": {"total": 60, "page": 1, "lastPage": 3}});
        serve(&api, get("/books"), taken(&body)).await;
        let content = started_with(&api.uri(), &store(), &settings(SensitiveContent::Hidden));
        content.books(&searching("e")).await.expect("page").value
    })
    .expect("runtime");
    assert!(page.books.is_empty());
    assert_eq!((page.hidden, page.total_pages), (2, 3));
}

/// What a request that started under the first value gives, when the value is the second by the
/// time it is answered.
async fn changed_during((before, after): (SensitiveContent, SensitiveContent)) -> Vec<String> {
    let api = common::server().await;
    let answer = taken(&page_json(&common::books(), 3)).set_delay(Duration::from_millis(300));
    serve(&api, get("/books"), answer).await;
    let value = settings(before);
    let content = started_with(&api.uri(), &store(), &value);
    let query = ListQuery::default();
    let change = async {
        asked(&api).await;
        value.set_sensitive_content(after).expect("value");
    };
    let (page, ()) = tokio::join!(content.books(&query), change);
    names(&page.expect("page").value)
}

/// Waits until the server got the request for the list.
async fn asked(api: &gatuno_testkit::HttpMock) {
    while requests(api, "/books").await.is_empty() {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[test]
fn a_value_that_changes_while_a_page_is_in_flight_rules_its_answer() {
    use SensitiveContent::{Hidden, Shown};
    let (hidden, shown) = block_on(async {
        let hidden = changed_during((Shown, Hidden)).await;
        (hidden, changed_during((Hidden, Shown)).await)
    })
    .expect("runtime");
    assert_eq!(hidden, ["Akira", "Claymore"]);
    assert_eq!(shown, ["Akira", "Berserk", "Claymore"]);
}
