//! Several books by their ids in one request (#948): what is asked, the order, a book the server
//! leaves out, and what is stored and answered offline.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{Book, Content, ContentError, Loaded, Origin, SensitiveContent};
use gatuno_core::{Ask, BookId, ErrorCode};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on};
use serde_json::{Value, json};

use common::{
    AKIRA, BERSERK, CLAYMORE, book_id, books, closed_port, fixture, get, page_json, received,
    requests, serve, server, server_with_books, settings, started, started_with, store, taken,
};

fn ids(texts: &[&str]) -> Vec<BookId> {
    texts.iter().map(|text| book_id(text)).collect()
}

fn titles(loaded: &Loaded<Vec<Book>>) -> (Vec<&str>, Origin) {
    let titles = loaded.value.iter().map(|book| book.title.as_str());
    (titles.collect(), loaded.origin)
}

async fn asked(content: &Content, texts: &[&str]) -> Loaded<Vec<Book>> {
    let found = content.books_by_ids(&ids(texts), Ask::Saved).await;
    found.expect("books")
}

#[test]
fn they_are_one_request_answered_in_the_order_asked_for() {
    block_on(one_request()).expect("runtime");
}

async fn one_request() {
    let api = server_with_books().await;
    let content = started(&api.uri(), &store());
    let found = asked(&content, &[CLAYMORE, AKIRA]).await;
    // The third book of the answer was not asked for.
    assert_eq!(titles(&found), (vec!["Claymore", "Akira"], Origin::Server));
    assert_eq!(content.book(&book_id(BERSERK)), Ok(None));
    let sent = requests(&api, "/books").await;
    let queries: Vec<_> = sent.iter().filter_map(|each| each.url.query()).collect();
    assert_eq!(queries, [format!("limit=5&ids={CLAYMORE}&ids={AKIRA}")]);
}

#[test]
fn the_page_asked_for_holds_every_id() {
    block_on(whole_page()).expect("runtime");
}

async fn whole_page() {
    let api = server_with_books().await;
    let text = |number: u32| format!("b0000000-0000-4000-8000-{number:012}");
    let many: Vec<BookId> = (1..=12).map(|number| book_id(&text(number))).collect();
    let content = started(&api.uri(), &store());
    content
        .books_by_ids(&many, Ask::Saved)
        .await
        .expect("books");
    let sent = requests(&api, "/books").await;
    let query = sent.first().and_then(|each| each.url.query());
    assert!(query.is_some_and(|text| text.starts_with("limit=12&")));
}

#[test]
fn no_id_asks_nothing() {
    block_on(no_id()).expect("runtime");
}

async fn no_id() {
    let api = server_with_books().await;
    let content = started(&api.uri(), &store());
    assert_eq!(
        titles(&asked(&content, &[]).await),
        (vec![], Origin::Server)
    );
    assert_eq!(received(&api).await, 0);
}

#[test]
fn hidden_sensitive_books_are_asked_for_and_answered_all_the_same() {
    block_on(exempt()).expect("runtime");
}

async fn exempt() {
    let api = server_with_books().await;
    let hidden = settings(SensitiveContent::Hidden);
    let content = started_with(&api.uri(), &store(), &hidden);
    let found = asked(&content, &[BERSERK]).await;
    assert_eq!(titles(&found).0, ["Berserk"]);
}

#[test]
fn offline_the_saved_ones_answer_in_the_order_asked_for() {
    block_on(offline()).expect("runtime");
}

async fn offline() {
    let api = server().await;
    let two = &books()[..2];
    serve(&api, get("/books"), taken(&page_json(two, 2))).await;
    let database = store();
    asked(&started(&api.uri(), &database), &[AKIRA, BERSERK]).await;
    let away = started(&closed_port(), &database);
    let found = asked(&away, &[BERSERK, CLAYMORE, AKIRA]).await;
    assert_eq!(titles(&found), (vec!["Berserk", "Akira"], Origin::Cache));
    let none = away.books_by_ids(&ids(&[CLAYMORE]), Ask::Saved).await;
    assert_eq!(none, Err(ContentError::Offline));
}

async fn failing(answer: ResponseTemplate, code: ErrorCode) {
    let api = server_with_books().await;
    let database = store();
    asked(&started(&api.uri(), &database), &[AKIRA]).await;
    let broken: HttpMock = server().await;
    serve(&broken, get("/books"), answer).await;
    let content = started(&broken.uri(), &database);
    let found = content.books_by_ids(&ids(&[AKIRA]), Ask::Saved).await;
    assert_eq!(found, Err(ContentError::Failed(code)));
}

#[test]
fn a_refusal_is_its_error_and_not_the_saved_books() {
    // A wait longer than the client takes, so the request is not sent again.
    let throttled = ResponseTemplate::new(429).insert_header("Retry-After", "60");
    block_on(failing(throttled, ErrorCode::TooManyRequests)).expect("runtime");
    let strange = taken(&json!({"data": "no list"}));
    block_on(failing(strange, ErrorCode::ServerError)).expect("runtime");
}

/// A book of a list answer whose 300 px cover has a rendition of 600 px too.
fn with_renditions() -> Value {
    let mut book = fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    book["coverVariants"] = json!([
        {"width": 600, "url": "https://cdn.example/akira_w600.webp"},
        {"width": 300, "url": book["cover"]},
    ]);
    book
}

#[test]
fn the_cover_is_the_one_file_of_the_book_and_replaces_the_stored_one() {
    block_on(cover()).expect("runtime");
}

async fn cover() {
    let database = store();
    let before = server_with_books().await;
    asked(&started(&before.uri(), &database), &[AKIRA]).await;
    let api = server().await;
    let page = page_json(&[with_renditions()], 1);
    serve(&api, get("/books"), taken(&page)).await;
    let content = started(&api.uri(), &database);
    let found = asked(&content, &[AKIRA]).await;
    let wanted = Some("https://cdn.example/akira_w600.webp");
    assert_eq!(found.value[0].cover.as_deref(), wanted);
    let stored = content.book(&book_id(AKIRA)).expect("store").expect("row");
    assert_eq!(stored.cover.as_deref(), wanted);
}
