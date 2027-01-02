//! One attempt to fetch a manifest for a download: the server only, a typed failure, and the
//! manifest cached when it arrives. The wire is the one of `chapters.rs`.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::time::Duration;

use gatuno_content::{Content, ManifestFailure};
use gatuno_core::{ChapterId, ErrorCode};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on, recorded_with};
use serde_json::json;

use common::{AKIRA, book_id, closed_port, get, serve, server, started, store, taken};

const ONE: &str = "c0000000-0000-4000-8000-000000000001";
const WAIT: Duration = Duration::from_secs(30);

fn chapter() -> ChapterId {
    ChapterId::new(ONE).expect("id")
}

fn body() -> serde_json::Value {
    recorded_with(
        "chapter-text",
        &json!({"id": ONE, "bookId": AKIRA, "title": "One", "index": "1.00000",
        "languageCode": "pt-BR", "contentType": "text", "content": "# Hi",
        "contentFormat": "markdown", "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

/// The content object over `api` with the book cached, so that a chapter is stored with it.
async fn opened(api: &HttpMock) -> Content {
    let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let route = format!("/books/{AKIRA}");
    serve(api, get(&route), taken(&common::details_json(&akira))).await;
    let content = started(&api.uri(), &store());
    content.book_details(&book_id(AKIRA)).await.expect("book");
    content
}

async fn failure_for(status: u16) -> Option<ManifestFailure> {
    let api = server().await;
    let route = format!("/chapters/{ONE}");
    let refused = ResponseTemplate::new(status);
    serve(&api, get(&route), refused).await;
    let content = opened(&api).await;
    content.fetch_chapter_manifest(&chapter(), WAIT).await.err()
}

async fn failures_for(statuses: &[u16]) -> Vec<Option<ManifestFailure>> {
    let mut answers = Vec::new();
    for status in statuses {
        answers.push(failure_for(*status).await);
    }
    answers
}

#[test]
fn an_attempt_gives_the_manifest_and_caches_it() {
    let (found, cached) = block_on(async {
        let api = server().await;
        serve(&api, get(&format!("/chapters/{ONE}")), taken(&body())).await;
        let content = opened(&api).await;
        let found = content.fetch_chapter_manifest(&chapter(), WAIT).await;
        (found, content.stored_manifest(&chapter()))
    })
    .expect("runtime");
    assert_eq!(
        found.ok().map(|each| each.chapter.chapter_id),
        Some(chapter())
    );
    assert!(matches!(cached, Ok(Some(_))));
}

#[test]
fn the_statuses_that_say_come_back_later_are_busy() {
    let statuses = [502, 503, 504];
    let answers = block_on(failures_for(&statuses)).expect("runtime");
    assert_eq!(answers, vec![Some(ManifestFailure::Busy); 3]);
}

/// The wait is one the client would make by itself for another request.
#[test]
fn too_many_requests_is_sent_once_and_gives_the_wait_to_the_caller() {
    let (failed, sent) = block_on(async {
        let api = server().await;
        let route = format!("/chapters/{ONE}");
        let refused = ResponseTemplate::new(429).insert_header("retry-after-short", "1");
        serve(&api, get(&route), refused).await;
        let content = opened(&api).await;
        let found = content.fetch_chapter_manifest(&chapter(), WAIT).await;
        (found.err(), api.request_count(&route).await)
    })
    .expect("runtime");
    let wait = Some(Duration::from_secs(1));
    assert_eq!((failed, sent), (Some(ManifestFailure::TooMany(wait)), 1));
}

#[test]
fn a_connection_cut_before_the_answer_is_a_timeout_not_busy() {
    let failed = block_on(async {
        let api = server().await;
        let route = format!("/chapters/{ONE}");
        let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(2));
        serve(&api, get(&route), slow).await;
        let content = opened(&api).await;
        content
            .fetch_chapter_manifest(&chapter(), Duration::from_millis(200))
            .await
    })
    .expect("runtime");
    assert_eq!(failed.err(), Some(ManifestFailure::TimedOut));
}

#[test]
fn another_status_is_not_busy() {
    let (missing, broken) =
        block_on(async { (failure_for(404).await, failure_for(500).await) }).expect("runtime");
    assert_eq!(missing, Some(ManifestFailure::NotFound));
    assert_eq!(
        broken,
        Some(ManifestFailure::Failed(ErrorCode::ServerError))
    );
}

#[test]
fn a_chapter_the_account_may_not_open_is_no_access() {
    let hidden = block_on(failure_for(403)).expect("runtime");
    assert_eq!(hidden, Some(ManifestFailure::Failed(ErrorCode::NoAccess)));
}

#[test]
fn a_server_that_cannot_be_reached_is_offline_and_the_cache_is_not_used() {
    let failed = block_on(async {
        let api = server().await;
        serve(&api, get(&format!("/chapters/{ONE}")), taken(&body())).await;
        let database = store();
        let content = opened(&api).await;
        content
            .fetch_chapter_manifest(&chapter(), WAIT)
            .await
            .expect("first");
        started(&closed_port(), &database)
            .fetch_chapter_manifest(&chapter(), WAIT)
            .await
    })
    .expect("runtime");
    assert_eq!(failed.err(), Some(ManifestFailure::Offline));
}
