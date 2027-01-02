//! A throttled server (#973): each list and read shows what is saved after one quick repeat, and
//! says why. The client without something saved sends four times, over 7 s.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{ChapterQuery, Content, ContentError, ListQuery, Origin};
use gatuno_core::{Ask, ChapterId, ErrorCode};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on};
use serde_json::json;

use common::{
    AKIRA, book_id, fixture, get, page_json, requests, serve, server, started, store, taken,
};

const ONE: &str = "c0000000-0000-4000-8000-000000000001";

/// What the server was asked and what came of it.
type Read = (Option<Origin>, usize);

fn routes() -> [String; 5] {
    [
        "/books".to_owned(),
        format!("/books/{AKIRA}"),
        format!("/books/{AKIRA}/chapters"),
        format!("/chapters/{ONE}"),
        "/tags".to_owned(),
    ]
}

/// A server that answers every read of the content.
async fn library() -> HttpMock {
    let api = server().await;
    let akira = fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let chapter = json!({"id": ONE, "bookId": AKIRA, "title": "One", "index": 1,
        "languageCode": "pt-BR", "contentType": "text", "scrapingStatus": "ready",
        "content": "saved", "contentFormat": "markdown"});
    let row = json!({"id": ONE, "title": "One", "index": 1, "languageCode": "pt-BR",
        "contentType": "text", "scrapingStatus": "ready", "read": false});
    let rows = json!({"data": [row], "nextCursor": null, "hasNextPage": false,
        "availableLanguages": ["pt-BR"]});
    let answers = [
        page_json(std::slice::from_ref(&akira), 1),
        common::details_json(&akira),
        rows,
        chapter,
        json!([]),
    ];
    for (route, answer) in routes().iter().zip(answers) {
        serve(&api, get(route), taken(&answer)).await;
    }
    api
}

/// The reads of the app, each with the route it asks.
async fn read(content: &Content, which: usize) -> Result<Origin, ContentError> {
    let book = book_id(AKIRA);
    match which {
        0 => content
            .books(&ListQuery::default())
            .await
            .map(|read| read.origin),
        1 => content.book_details(&book).await.map(|read| read.origin),
        2 => {
            let query = ChapterQuery::new(book);
            content.chapters(&query).await.map(|read| read.origin)
        }
        3 => {
            let one = ChapterId::new(ONE).map_err(|_| ContentError::Offline)?;
            content.chapter_manifest(&one).await.map(|read| read.origin)
        }
        _ => content.tags().await.map(|read| read.origin),
    }
}

/// Reads everything once, then has the server refuse everything.
async fn read_then_throttle() -> (HttpMock, Content) {
    let api = library().await;
    let content = started(&api.uri(), &store());
    for which in 0..5 {
        read(&content, which).await.expect("saved");
    }
    api.reset().await.expect("reset");
    for route in routes() {
        serve(&api, get(&route), ResponseTemplate::new(429)).await;
    }
    (api, content)
}

/// Each read again, from the server that refuses.
async fn read_while_throttled() -> Vec<Read> {
    let (api, content) = read_then_throttle().await;
    let mut found = Vec::new();
    for (which, route) in routes().iter().enumerate() {
        let origin = read(&content, which).await.ok();
        found.push((origin, requests(&api, route).await.len()));
    }
    found
}

#[test]
fn every_saved_read_shows_after_one_repeat_and_is_marked() {
    let found = block_on(read_while_throttled()).expect("runtime");
    assert_eq!(found, vec![(Some(Origin::Limited), 2); 5]);
}

/// The books of `search` from a server that refuses, with one book saved.
async fn searched(search: &str) -> Result<Vec<String>, ContentError> {
    let api = library().await;
    let content = started(&api.uri(), &store());
    read(&content, 0).await.expect("saved");
    api.reset().await.expect("reset");
    let refusal = ResponseTemplate::new(429).insert_header("Retry-After", "60");
    serve(&api, get("/books"), refusal).await;
    let query = ListQuery {
        search: Some(search.to_owned()),
        ..ListQuery::default()
    };
    let found = content.books(&query).await?;
    Ok(found
        .value
        .books
        .into_iter()
        .map(|book| book.title)
        .collect())
}

#[test]
fn a_search_no_saved_book_matches_is_too_many_requests_and_not_an_empty_list() {
    let found = block_on(searched("Berserk")).expect("runtime");
    assert_eq!(found, Err(ContentError::Failed(ErrorCode::TooManyRequests)));
    let found = block_on(searched("Akira")).expect("runtime");
    assert_eq!(found, Ok(vec!["Akira".to_owned()]));
}

#[test]
fn a_refresh_that_is_throttled_fails_with_why() {
    let found = block_on(async {
        let api = library().await;
        let content = started(&api.uri(), &store());
        read(&content, 0).await.expect("saved");
        api.reset().await.expect("reset");
        let refusal = ResponseTemplate::new(429).insert_header("Retry-After", "60");
        serve(&api, get("/books"), refusal).await;
        content
            .books_by_ids(&[book_id(AKIRA)], Ask::Server)
            .await
            .map(|read| read.origin)
    })
    .expect("runtime");
    assert_eq!(found, Err(ContentError::Failed(ErrorCode::TooManyRequests)));
}
