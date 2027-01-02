//! A guest and the real `content`: the chapter list paged over `HttpMock`, with the real
//! `gatuno-session` signed out over the fake secret store.
//!
//! `DOWN-G6`: v0.4.1 refused a guest; triage #543 made it a fix, so a guest queues, resumes and
//! retries like a signed-in user. The bodies are what `GET /books/:id` and
//! `GET /books/:id/chapters` send, as `gatuno-content` reads them.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use gatuno_content::{Content, CoverKeeper, Wiring};
use gatuno_core::{ServerAddress, UserId};
use gatuno_downloads::{
    Catalog, ContentCatalog, DiskFiles, DownloadError, Downloads, Event, Failure, Ports, Request,
    Selection, State, StoredRecords,
};
use gatuno_http::{Config, Http};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::wiremock::matchers::{method, path, query_param};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, recorded_first, recorded_with};
use serde_json::{Value, json};

use common::{AKIRA, Pins, book, chapter, store};

fn book_body() -> Value {
    recorded_with(
        "book",
        &json!({"id": AKIRA, "title": "Akira", "description": null, "cover": null,
        "coverMetadata": null, "type": "manga", "publication": 1988, "totalChapters": 3,
        "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
        "authors": [], "tags": [], "sensitiveContent": []}),
    )
    .expect("recorded")
}

fn item(number: u32) -> Value {
    recorded_first(
        "chapters",
        &json!({"id": chapter(number).as_str(), "title": format!("Chapter {number}"),
           "index": number, "languageCode": "pt-BR", "contentType": "image",
           "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

fn list(data: &[Value], next: Option<&str>) -> Value {
    recorded_with(
        "chapters",
        &json!({"data": data, "nextCursor": next, "hasNextPage": next.is_some(),
           "availableLanguages": ["pt-BR"]}),
    )
    .expect("recorded")
}

async fn serve(api: &HttpMock) {
    let json = |body: &Value| ResponseTemplate::new(200).set_body_json(body);
    let health = Mock::given(method("GET")).and(path("/health/liveness"));
    health
        .respond_with(ResponseTemplate::new(200))
        .mount(api.server())
        .await;
    let details = Mock::given(method("GET")).and(path(format!("/books/{AKIRA}")));
    details
        .respond_with(json(&book_body()))
        .mount(api.server())
        .await;
    let route = format!("/books/{AKIRA}/chapters");
    let last = Mock::given(method("GET"))
        .and(path(route.clone()))
        .and(query_param("cursor", "Mg=="));
    last.respond_with(json(&list(&[item(3)], None)))
        .mount(api.server())
        .await;
    let first = Mock::given(method("GET")).and(path(route));
    first
        .respond_with(json(&list(&[item(1), item(2)], Some("Mg=="))))
        .mount(api.server())
        .await;
}

fn content_on(
    server: &str,
    database: &Arc<gatuno_store::Database>,
) -> (Arc<Session>, Arc<Content>) {
    let address = ServerAddress::new(server).expect("address");
    let secrets: Arc<dyn gatuno_session::SecretStore> = Arc::new(FakeSecretStore::new());
    let origin = address.origin().clone();
    let session = Session::with_auth_state(Arc::clone(&secrets), origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let http = Arc::new(Http::build(config).expect("client"));
    let home = tempfile::tempdir().expect("directory");
    let file = home.path().join("settings.json");
    let settings = Arc::new(gatuno_preferences::open(file, secrets));
    let _kept = home.keep();
    let wiring = Wiring {
        database: Arc::clone(database),
        session: Arc::clone(&session),
        http,
        settings,
    };
    (session, Arc::new(Content::build(wiring)))
}

fn downloads_over(content: Arc<Content>, database: Arc<gatuno_store::Database>) -> Downloads {
    let root = std::env::temp_dir();
    let covers: Arc<dyn CoverKeeper> = Arc::new(Pins::default());
    Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(database, common::Users::guest())),
        catalog: Arc::new(ContentCatalog::new(content)),
        files: Arc::new(DiskFiles::new(root)),
        covers,
    })
}

async fn guest_downloads(server: &str) -> Downloads {
    let database = store();
    let (session, content) = content_on(server, &database);
    assert_eq!(session.scope().user_id(), None::<&UserId>);
    content.book_details(&book(AKIRA)).await.expect("book");
    downloads_over(content, database)
}

async fn ask(
    downloads: &Downloads,
    asked: Request,
    selection: &Selection,
) -> Result<u32, DownloadError> {
    let done = downloads.apply(asked, selection).await;
    done.map(|applied| applied.changed)
}

async fn changed(downloads: &Downloads, asked: Request, number: u32) -> Result<u32, DownloadError> {
    let selection = Selection::Chapters(vec![chapter(number)]);
    ask(downloads, asked, &selection).await
}

/// A guest pauses and resumes a chapter, and retries one that failed.
async fn controls(downloads: &Downloads) {
    assert_eq!(changed(downloads, Request::Pause, 1).await, Ok(1));
    assert_eq!(changed(downloads, Request::Resume, 1).await, Ok(1));
    downloads
        .report(&chapter(2), Event::Stopped(Failure::Server))
        .expect("failed");
    assert_eq!(changed(downloads, Request::Retry, 2).await, Ok(1));
    assert_eq!(downloads.state(&chapter(2)), Ok(Some(State::QUEUED)));
}

async fn whole(downloads: &Downloads, asked: Request) -> Result<u32, DownloadError> {
    ask(downloads, asked, &Selection::Book(book(AKIRA))).await
}

async fn guest_session() {
    let api = HttpMock::start().await;
    serve(&api).await;
    let downloads = guest_downloads(&api.uri()).await;
    queue_book(&downloads).await;
    controls(&downloads).await;
    drop_book(&downloads).await;
}

async fn queue_book(downloads: &Downloads) {
    assert_eq!(whole(downloads, Request::Download).await, Ok(3));
}

async fn drop_book(downloads: &Downloads) {
    assert_eq!(whole(downloads, Request::Delete).await, Ok(3));
}

#[test]
fn a_guest_downloads_a_whole_book_through_the_chapter_list_of_content() {
    block_on(guest_session()).expect("runtime");
}

async fn cached_list_offline() {
    let api = HttpMock::start().await;
    serve(&api).await;
    let database = store();
    let (_, online) = content_on(&api.uri(), &database);
    online.book_details(&book(AKIRA)).await.expect("book");
    let query = gatuno_content::ChapterQuery::new(book(AKIRA));
    online.chapters(&query).await.expect("list");
    let (_, offline) = content_on(&common::closed_port(), &database);
    let downloads = downloads_over(offline, database);
    let whole = Selection::Book(book(AKIRA));
    let result = ask(&downloads, Request::Download, &whole).await;
    assert_eq!(result, Err(DownloadError::NeedsConnection));
}

#[test]
fn a_whole_book_needs_the_server_even_when_its_list_is_cached() {
    block_on(cached_list_offline()).expect("runtime");
}

#[test]
fn the_count_of_a_book_is_the_one_of_the_server_and_never_a_saved_one() {
    let outcome = block_on(counts());
    assert_eq!(outcome.expect("runtime"), (Some(3), None));
}

/// What the catalog says of the book with the server there, and with it gone and the book saved.
async fn counts() -> (Option<u32>, Option<u32>) {
    let (api, database) = (HttpMock::start().await, store());
    serve(&api).await;
    let (_session, content) = content_on(&api.uri(), &database);
    let there = ContentCatalog::new(content).stated(&book(AKIRA)).await;
    let (_session, content) = content_on(&common::closed_port(), &database);
    assert!(content.book(&book(AKIRA)).expect("cache").is_some());
    let gone = ContentCatalog::new(content).stated(&book(AKIRA)).await;
    (there, gone)
}

#[test]
fn the_catalog_says_the_language_of_each_chapter_and_the_one_chosen_for_the_book() {
    block_on(async {
        let api = HttpMock::start().await;
        serve(&api).await;
        let database = store();
        let (session, content) = content_on(&api.uri(), &database);
        content.book_details(&book(AKIRA)).await.expect("book");
        let catalog = ContentCatalog::new(Arc::clone(&content));
        assert_eq!(catalog.chosen_language(&book(AKIRA)), Ok(None));
        content
            .choose_language(&session.scope(), (&book(AKIRA), Some("pt-BR")))
            .expect("chosen");
        let page = catalog.page(&book(AKIRA), None).await.expect("page");
        let listed: Vec<_> = page.chapters.iter().map(|each| &each.language).collect();
        assert_eq!(
            listed,
            [&Some("pt-BR".to_owned()), &Some("pt-BR".to_owned())]
        );
        let cached = catalog.language_of(&chapter(1));
        assert_eq!(cached, Ok(Some("pt-BR".to_owned())));
        let chosen = catalog.chosen_language(&book(AKIRA));
        assert_eq!(chosen, Ok(Some("pt-BR".to_owned())));
    })
    .expect("runtime");
}
