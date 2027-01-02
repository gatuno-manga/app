//! A 403 to a token at its end whose refresh gets no answer (#946): nobody knows whether the
//! account may open the chapter, so it counts as no answer and the read shows what is saved. A 403
//! that is believed does not.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use gatuno_content::{Content, ContentError, Loaded, Manifest, Origin, Wiring};
use gatuno_core::{ChapterId, ErrorCode, ServerAddress, UserId};
use gatuno_http::{Config, Http};
use gatuno_preferences::SensitiveContent;
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on};
use serde_json::json;

use common::{AKIRA, book_id, get, serve, server, settings, store, taken};

const ONE: &str = "c0000000-0000-4000-8000-000000000001";
/// The time of the server when it refuses, and the same in seconds since the Unix epoch.
const DATE: &str = "Thu, 01 Jan 2026 00:00:00 GMT";
const NOW: u64 = 1_767_225_600;

/// The content of a signed-in reader whose token ends at `expires_at`. Every refresh of the
/// session ends without an answer.
fn content_of(api: &HttpMock, expires_at: u64) -> Content {
    let address = ServerAddress::new(&api.uri()).expect("address");
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(AKIRA).expect("id"),
        roles: Vec::new(),
        expires_at,
    };
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &auth);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    Content::build(Wiring {
        database: store(),
        session,
        http: Arc::new(Http::build(config).expect("client")),
        settings: settings(SensitiveContent::Shown),
    })
}

fn route() -> String {
    format!("/chapters/{ONE}")
}

/// A server with the book and its chapter.
async fn library() -> HttpMock {
    let api = server().await;
    let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let book = taken(&common::details_json(&akira));
    serve(&api, get(&format!("/books/{AKIRA}")), book).await;
    let chapter = json!({"id": ONE, "bookId": AKIRA, "title": "One", "index": 1,
        "languageCode": "pt-BR", "contentType": "text", "scrapingStatus": "ready",
        "content": "saved", "contentFormat": "markdown"});
    serve(&api, get(&route()), taken(&chapter)).await;
    api
}

/// What a chapter read before opens with once the server refuses it, `left` seconds before the
/// token ends.
async fn refused_later(left: u64) -> Result<Loaded<Manifest>, ContentError> {
    let api = library().await;
    let content = content_of(&api, NOW.saturating_add(left));
    let one = ChapterId::new(ONE).expect("id");
    content.book_details(&book_id(AKIRA)).await.expect("book");
    content.chapter_manifest(&one).await.expect("read before");
    api.reset().await.expect("reset");
    let refusal = ResponseTemplate::new(403).insert_header("date", DATE);
    serve(&api, get(&route()), refusal).await;
    content.chapter_manifest(&one).await
}

#[test]
fn a_403_that_could_not_be_checked_shows_the_saved_chapter() {
    let opened = block_on(refused_later(0)).expect("runtime");
    assert_eq!(opened.expect("saved").origin, Origin::Cache);
}

#[test]
fn a_403_that_is_believed_does_not() {
    let opened = block_on(refused_later(61)).expect("runtime");
    let refused = ContentError::Failed(ErrorCode::NoAccess);
    assert_eq!(opened.err(), Some(refused));
}
