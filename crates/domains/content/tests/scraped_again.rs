//! A chapter the server scrapes again (#949): the status goes back to `process`, and to `error`
//! when that fails, while the answer of the chapter still has its content. What could be read
//! stays readable, a chapter never seen ready stays as the server says, and a stored manifest is
//! replaced only by one that has something to open.
//!
//! The bodies are what `GET /books/:id/chapters` and `GET /chapters/:id` send, read from
//! gatuno-manga/api at v2.7.0 (`ChapterService.getChapter`, `ChapterService.resetChapter`).

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::sync::Arc;
use std::time::Duration;

use gatuno_content::{
    Chapter, ChapterContent, ChapterQuery, Content, ContentError, Manifest, ScrapingStatus,
    Unfinished,
};
use gatuno_core::{ChapterId, ErrorCode};
use gatuno_store::Database;
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on, recorded_first, recorded_with};
use serde_json::{Value, json};

use common::{AKIRA, book_id, closed_port, get, serve, server, started, store, taken};

const ONE: &str = "c0000000-0000-4000-8000-000000000001";
const KINDS: [&str; 3] = ["image", "document", "text"];
const WAIT: Duration = Duration::from_secs(30);

fn one() -> ChapterId {
    ChapterId::new(ONE).expect("id")
}

/// The chapter with no content, in the kind and the status given.
fn bare(kind: &str, status: Option<&str>) -> Value {
    json!({"id": ONE, "bookId": AKIRA, "title": "One", "index": 1, "languageCode": "pt-BR",
           "contentType": kind, "scrapingStatus": status, "content": null, "contentFormat": null,
           "documentPath": null, "documentFormat": null})
}

/// The chapter with its content; `name` is in it, to tell two versions apart.
fn full(kind: &str, status: Option<&str>, name: &str) -> Value {
    let mut body = bare(kind, status);
    match kind {
        "image" => {
            body["pages"] = json!([
                {"index": 1, "path": format!("https://cdn.example/{name}.webp"), "metadata": null}
            ]);
        }
        "document" => {
            body["documentPath"] = json!(format!("https://cdn.example/{name}.epub"));
            body["documentFormat"] = json!("epub");
        }
        _ => {
            body["content"] = json!(name);
            body["contentFormat"] = json!("markdown");
        }
    }
    body
}

/// What a content holds, by the name its version was made with. `None` when it holds nothing.
fn version(content: &ChapterContent) -> Option<&str> {
    let text = match content {
        ChapterContent::Images { pages } => pages.first()?.url.as_str(),
        ChapterContent::Document { url, .. } => url.as_str(),
        ChapterContent::Text { content, .. } => content.as_str(),
        ChapterContent::NotReady(_) => return None,
    };
    let name = text.trim_start_matches("https://cdn.example/");
    name.split('.').next()
}

/// A server whose answers change, and a device with the book cached.
struct Device {
    api: HttpMock,
    database: Arc<Database>,
    content: Content,
}

impl Device {
    async fn new() -> Self {
        let api = server().await;
        let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
        let route = format!("/books/{AKIRA}");
        serve(&api, get(&route), taken(&common::details_json(&akira))).await;
        let database = store();
        let content = started(&api.uri(), &database);
        content.book_details(&book_id(AKIRA)).await.expect("book");
        Self {
            api,
            database,
            content,
        }
    }

    /// A device that opened the chapter when it was ready.
    async fn that_read(kind: &str) -> Self {
        let device = Self::new().await;
        let first = device.opens(&full(kind, Some("ready"), "first")).await;
        assert_eq!(version(&first.content), Some("first"));
        device
    }

    async fn answers(&self, answer: ResponseTemplate) {
        self.api.reset().await.expect("reset");
        serve(&self.api, get(&format!("/chapters/{ONE}")), answer).await;
    }

    async fn opens(&self, body: &Value) -> Manifest {
        self.answers(taken(body)).await;
        let opened = self.content.chapter_manifest(&one()).await;
        opened.expect("manifest").value
    }

    /// The row of the chapter in the list, when the server says `status`.
    async fn lists(&self, kind: &str, status: Option<&str>) -> Chapter {
        self.api.reset().await.expect("reset");
        let item = recorded_first(
            "chapters",
            &json!({"id": ONE, "title": "One", "index": 1, "languageCode": "pt-BR",
                          "contentType": kind, "scrapingStatus": status}),
        )
        .expect("recorded");
        let page = recorded_with(
            "chapters",
            &json!({"data": [item], "nextCursor": null, "hasNextPage": false,
                          "availableLanguages": ["pt-BR"]}),
        )
        .expect("recorded");
        let route = format!("/books/{AKIRA}/chapters");
        serve(&self.api, get(&route), taken(&page)).await;
        row_of(&self.content).await
    }

    fn offline(&self) -> Content {
        started(&closed_port(), &self.database)
    }

    fn stored(&self) -> Manifest {
        let stored = self.content.stored_manifest(&one());
        stored.expect("read").expect("stored")
    }
}

async fn row_of(content: &Content) -> Chapter {
    let listed = content.chapters(&ChapterQuery::new(book_id(AKIRA))).await;
    let mut chapters = listed.expect("list").value.chapters;
    chapters.pop().expect("row")
}

fn status_of(name: Option<&str>) -> Option<ScrapingStatus> {
    name.and_then(ScrapingStatus::from_name)
}

/// Runs `check` for each of the cases, each on a runtime of its own.
fn each<Case, Checked: Future<Output = ()>>(
    cases: impl IntoIterator<Item = Case>,
    check: impl Fn(Case) -> Checked,
) {
    for case in cases {
        block_on(check(case)).expect("runtime");
    }
}

/// Every kind with each of the statuses.
fn kinds_with(statuses: &[&'static str]) -> Vec<(&'static str, &'static str)> {
    let of_kind = |kind: &'static str| statuses.iter().map(move |status| (kind, *status));
    KINDS.into_iter().flat_map(of_kind).collect()
}

async fn is_ready_with_content((kind, status): (&'static str, &'static str)) {
    let device = Device::new().await;
    let found = device.opens(&full(kind, Some(status), "first")).await;
    let case = format!("{kind} {status}");
    assert_eq!(version(&found.content), Some("first"), "{case}");
    assert_eq!(found.chapter.status, Some(ScrapingStatus::Ready), "{case}");
    assert_eq!(device.stored(), found, "{case}");
}

#[test]
fn an_answer_with_content_is_a_ready_chapter_in_every_status_and_kind() {
    each(
        kinds_with(&["ready", "process", "error"]),
        is_ready_with_content,
    );
}

async fn opens_with_no_status(kind: &'static str) {
    let device = Device::new().await;
    let found = device.opens(&full(kind, None, "first")).await;
    assert_eq!(version(&found.content), Some("first"), "{kind}");
    assert_eq!(found.chapter.status, None, "{kind}");
    assert_eq!(device.stored(), found, "{kind}");
}

#[test]
fn an_answer_with_no_status_opens_in_every_kind() {
    each(KINDS, opens_with_no_status);
}

/// The chapter with the fields of its content there and empty.
fn emptied(kind: &str, status: &str) -> Value {
    let mut body = full(kind, Some(status), "first");
    match kind {
        "image" => body["pages"] = json!([]),
        "document" => body["documentPath"] = json!(""),
        _ => body["content"] = json!(""),
    }
    body
}

/// The answers of a chapter without its content: the fields left empty or `null`.
fn without_content(statuses: &[&'static str]) -> Vec<(&'static str, Value)> {
    let bodies = |(kind, status)| {
        [
            (kind, bare(kind, Some(status))),
            (kind, emptied(kind, status)),
        ]
    };
    kinds_with(statuses).into_iter().flat_map(bodies).collect()
}

async fn is_not_ready((_, body): (&'static str, Value)) {
    let device = Device::new().await;
    let found = device.opens(&body).await;
    let state = match body["scrapingStatus"].as_str() {
        Some("process") => Unfinished::Processing,
        _ => Unfinished::Failed,
    };
    assert_eq!(found.content, ChapterContent::NotReady(state), "{body}");
    let status = status_of(body["scrapingStatus"].as_str());
    assert_eq!(found.chapter.status, status, "{body}");
    assert_eq!(device.stored(), found, "{body}");
}

#[test]
fn an_unfinished_answer_with_no_content_is_not_ready_in_every_kind() {
    each(without_content(&["process", "error"]), is_not_ready);
}

#[test]
fn a_ready_answer_with_no_page_has_no_page() {
    let found = block_on(async {
        let device = Device::new().await;
        device.opens(&bare("image", Some("ready"))).await
    });
    let content = found.expect("runtime").content;
    assert_eq!(content, ChapterContent::Images { pages: Vec::new() });
}

async fn is_malformed(kind: &'static str) {
    let device = Device::new().await;
    let body = bare(kind, Some("ready"));
    device.answers(taken(&body)).await;
    let refused = device.content.chapter_manifest(&one()).await.err();
    let malformed = ContentError::Failed(ErrorCode::ServerError);
    assert_eq!(refused, Some(malformed), "{kind}");
}

#[test]
fn a_ready_answer_with_no_text_or_file_is_malformed() {
    each(["document", "text"], is_malformed);
}

async fn row_stays_ready((kind, status): (&'static str, &'static str)) {
    let device = Device::that_read(kind).await;
    let row = device.lists(kind, Some(status)).await;
    let cached = row_of(&device.offline()).await;
    let alone = device.content.chapter(&one()).expect("read");
    let ready = Some(ScrapingStatus::Ready);
    assert_eq!(row.status, ready, "{kind} {status}, online");
    assert_eq!(cached.status, ready, "{kind} {status}, offline");
    assert_eq!(alone.expect("row").status, ready, "{kind} {status}, cached");
}

#[test]
fn a_row_of_the_list_stays_ready_when_this_device_has_the_content() {
    each(kinds_with(&["process", "error", "ready"]), row_stays_ready);
}

async fn row_is_as_the_server_says(status: Option<&'static str>) {
    let device = Device::new().await;
    let row = device.lists("image", status).await;
    assert_eq!(row.status, status_of(status));
    assert_eq!(row_of(&device.offline()).await, row);
}

#[test]
fn a_row_of_a_chapter_never_seen_ready_stays_as_the_server_says() {
    let statuses = [Some("process"), Some("error"), Some("ready"), None];
    each(statuses, row_is_as_the_server_says);
}

async fn row_is_not_opened_by((kind, body): (&'static str, Value)) {
    let device = Device::new().await;
    device.opens(&body).await;
    let row = device.lists(kind, Some("process")).await;
    assert_eq!(row.status, Some(ScrapingStatus::Processing), "{body}");
    let cached = row_of(&device.offline()).await;
    assert_eq!(cached.status, Some(ScrapingStatus::Processing), "{body}");
}

#[test]
fn a_stored_manifest_with_nothing_in_it_does_not_open_the_row() {
    let ready = KINDS.map(|kind| (kind, emptied(kind, "ready")));
    let unfinished = without_content(&["process"]);
    each(ready.into_iter().chain(unfinished), row_is_not_opened_by);
}

async fn keeps_the_stored_one((kind, body): (&'static str, Value)) {
    let device = Device::that_read(kind).await;
    let answered = device.opens(&body).await;
    assert!(!answered.content.has_some(), "{body}: the server's answer");
    let offline = device.offline().chapter_manifest(&one()).await;
    let kept = device.stored();
    assert_eq!(version(&kept.content), Some("first"), "{body}");
    assert_eq!(kept.chapter.status, Some(ScrapingStatus::Ready), "{body}");
    assert_eq!(offline.expect("offline").value, kept, "{body}");
}

#[test]
fn an_answer_with_no_content_does_not_replace_a_stored_manifest_that_has_some() {
    let ready = KINDS.map(|kind| (kind, emptied(kind, "ready")));
    let unfinished = without_content(&["process", "error"]);
    each(ready.into_iter().chain(unfinished), keeps_the_stored_one);
}

#[test]
fn the_attempt_of_a_download_gets_no_content_and_keeps_the_stored_manifest() {
    block_on(async {
        let device = Device::that_read("image").await;
        let body = bare("image", Some("process"));
        device.answers(taken(&body)).await;
        let fetched = device.content.fetch_chapter_manifest(&one(), WAIT).await;
        let content = fetched.expect("answer").content;
        assert_eq!(content, ChapterContent::NotReady(Unfinished::Processing));
        assert_eq!(version(&device.stored().content), Some("first"));
    })
    .expect("runtime");
}

async fn reads_the_old_then_the_new(kind: &'static str) {
    let device = Device::that_read(kind).await;
    let during = device.opens(&full(kind, Some("process"), "first")).await;
    let listed = device.lists(kind, Some("process")).await;
    assert_eq!(listed.status, Some(ScrapingStatus::Ready), "{kind}");
    let after = device.opens(&full(kind, Some("ready"), "second")).await;
    let read = [version(&during.content), version(&after.content)];
    assert_eq!(read, [Some("first"), Some("second")], "{kind}");
    assert_eq!(device.stored(), after, "{kind}");
}

#[test]
fn ready_process_ready_reads_the_old_content_and_then_the_new_one() {
    each(KINDS, reads_the_old_then_the_new);
}

async fn takes_the_new_one((kind, status): (&'static str, &'static str)) {
    let device = Device::that_read(kind).await;
    device.opens(&full(kind, Some(status), "second")).await;
    let stored = device.stored();
    assert_eq!(version(&stored.content), Some("second"), "{kind} {status}");
}

#[test]
fn new_content_replaces_the_stored_one_while_the_status_is_still_unfinished() {
    each(kinds_with(&["process", "error"]), takes_the_new_one);
}

async fn is_refused((status, code): (u16, ErrorCode)) {
    let device = Device::that_read("image").await;
    device.lists("image", Some("process")).await;
    device.answers(ResponseTemplate::new(status)).await;
    let refused = device.content.chapter_manifest(&one()).await.err();
    assert_eq!(refused, Some(ContentError::Failed(code)));
}

#[test]
fn a_chapter_deleted_or_hidden_on_the_server_is_not_answered_from_the_stored_manifest() {
    let answers = [(404, ErrorCode::NotFound), (403, ErrorCode::Validation)];
    each(answers, is_refused);
}
