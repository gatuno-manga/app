//! Several chapters asked for by their ids in one request (#132).
//!
//! The answer is what `POST /chapters/batch/data` sends in v2.7.0
//! (`ChapterService.mapChaptersForSync`): a bare list of the chapter entity with its `bookId`,
//! made here from the recorded answer of one chapter.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{Content, ContentError};
use gatuno_core::ChapterId;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, block_on, recorded_with};
use serde_json::{Value, json};

use common::{AKIRA, book_id, closed_port, get, requests, serve, server, started, store, taken};

const ONE: &str = "c0000000-0000-4000-8000-000000000001";
const TWO: &str = "c0000000-0000-4000-8000-000000000002";
const BATCH: &str = "/chapters/batch/data";

fn chapter_id(text: &str) -> ChapterId {
    ChapterId::new(text).expect("id")
}

fn entity(chapter: &str, index: &str) -> Value {
    recorded_with(
        "chapter-images",
        &json!({"id": chapter, "bookId": AKIRA, "bookTitle": "Akira", "index": index}),
    )
    .expect("recorded")
}

/// A server with the book `AKIRA` and two of its chapters by their ids.
async fn serving() -> HttpMock {
    let api = server().await;
    let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let route = format!("/books/{AKIRA}");
    serve(&api, get(&route), taken(&common::details_json(&akira))).await;
    let list = json!([entity(ONE, "1.00000"), entity(TWO, "2.50000")]);
    let mock = Mock::given(method("POST")).and(path(BATCH));
    mock.respond_with(taken(&list)).mount(api.server()).await;
    api
}

/// The numbers of the two chapters asked for, and the content object they were asked through.
async fn asked(api: &HttpMock) -> (Content, Vec<f64>) {
    let content = started(&api.uri(), &store());
    content.book_details(&book_id(AKIRA)).await.expect("book");
    let ids = [chapter_id(ONE), chapter_id(TWO)];
    let found = content.chapters_by_ids(&ids).await.expect("chapters");
    let numbers = found.iter().map(|each| each.index).collect();
    (content, numbers)
}

#[test]
fn the_chapters_come_in_one_request_and_are_kept_with_their_book() {
    block_on(async {
        let api = serving().await;

        let (content, numbers) = asked(&api).await;

        assert_eq!(numbers, [1.0, 2.5]);
        let sent = requests(&api, BATCH).await;
        assert_eq!(sent.len(), 1);
        let body: Vec<String> = serde_json::from_slice(&sent[0].body).expect("ids");
        assert_eq!(body, [ONE, TWO]);
        let kept = content.chapter(&chapter_id(TWO)).expect("store");
        let kept = kept.expect("kept");
        assert_eq!((kept.index, kept.neighbours), (2.5, None));
    })
    .expect("runtime");
}

#[test]
fn nothing_is_asked_for_no_id_and_a_server_that_is_away_is_offline() {
    block_on(async {
        let api = server().await;
        let content = started(&api.uri(), &store());
        assert_eq!(content.chapters_by_ids(&[]).await, Ok(Vec::new()));
        assert!(requests(&api, BATCH).await.is_empty());

        let away = started(&closed_port(), &store());
        assert_eq!(
            away.chapters_by_ids(&[chapter_id(ONE)]).await,
            Err(ContentError::Offline)
        );
    })
    .expect("runtime");
}

#[test]
fn a_refusal_is_a_failure_with_its_code() {
    block_on(async {
        let api = server().await;
        let mock = Mock::given(method("POST")).and(path(BATCH));
        mock.respond_with(ResponseTemplate::new(500))
            .mount(api.server())
            .await;
        let content = started(&api.uri(), &store());
        let found = content.chapters_by_ids(&[chapter_id(ONE)]).await;
        assert!(matches!(found, Err(ContentError::Failed(_))), "{found:?}");
    })
    .expect("runtime");
}

/// Longer than the client's usual wait for an answer.
#[test]
fn a_slow_answer_with_many_chapters_is_waited_for() {
    block_on(async {
        let api = server().await;
        let list = json!([entity(ONE, "1.00000")]);
        let slow = taken(&list).set_delay(std::time::Duration::from_secs(4));
        let mock = Mock::given(method("POST")).and(path(BATCH));
        mock.respond_with(slow).mount(api.server()).await;
        let content = started(&api.uri(), &store());
        let found = content.chapters_by_ids(&[chapter_id(ONE)]).await;
        assert_eq!(found.map(|chapters| chapters.len()), Ok(1));
    })
    .expect("runtime");
}
