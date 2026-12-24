//! What the tests of the crate share: the content object over the real `gatuno-http` and
//! `gatuno-session`, on `HttpMock`, the fake secret store and the in-memory store.

use std::sync::Arc;

use gatuno_content::{Content, Wiring};
use gatuno_core::{BookId, ServerAddress};
use gatuno_http::{Config, Http};
use gatuno_preferences::{SensitiveContent, Settings};
use gatuno_session::{Session, TestAuth};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, MockBuilder, Request, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, in_memory_store};
use serde_json::{Value, json};

/// A book of the fixtures.
pub const AKIRA: &str = "123e4567-e89b-12d3-a456-426614174001";
/// A second book.
pub const BERSERK: &str = "123e4567-e89b-12d3-a456-426614174002";
/// A third book, never listed.
pub const CLAYMORE: &str = "123e4567-e89b-12d3-a456-426614174003";
/// A tag of the fixtures.
pub const ACTION: &str = "5f1c1c52-0000-4000-8000-0000000000a1";
/// An author of the fixtures.
pub const OTOMO: &str = "5f1c1c52-0000-4000-8000-0000000000b1";

/// The id of a fixture.
///
/// # Panics
/// Never: the ids are constants.
#[must_use]
pub fn book_id(text: &str) -> BookId {
    BookId::new(text).expect("id")
}

/// What a fixture book is made of.
#[derive(Debug, Clone, Copy)]
pub struct Spec<'spec> {
    /// The id.
    pub book: &'spec str,
    /// The title.
    pub title: &'spec str,
    /// The type, as the api spells it.
    pub kind: &'spec str,
    /// The year of publication.
    pub year: u32,
    /// The sensitive-content classes.
    pub classes: &'spec [&'spec str],
}

/// The `ImageMetadata` of the api.
fn cover_json() -> Value {
    json!({"width": 300, "height": 450, "sizeBytes": 1234, "mimeType": "image/webp",
           "blurHash": "LEHV6n", "entropy": 6.5})
}

/// The `SensitiveContent` entities of the api for the class names.
fn sensitive_json(classes: &[&str]) -> Vec<Value> {
    let each = |name: &&str| json!({"id": format!("sc-{name}"), "name": name, "weight": 2});
    classes.iter().map(each).collect()
}

/// A book of the list with no relations, as a server that does not load them sends it.
///
/// # Panics
/// Never: a book is an object.
#[must_use]
pub fn without_relations() -> Value {
    let mut bare = fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    for key in ["authors", "tags", "sensitiveContent"] {
        bare.as_object_mut().expect("object").remove(key);
    }
    bare
}

/// One book as `GET /books` and `GET /books/:id` send it.
///
/// It is the `Book` entity of the api with `cover` and `coverMetadata` in place of `covers`.
/// Read from gatuno-manga/api at 1bddf0d48a1db8288c8bfcd128ac03ac799d8cee
/// (`books/domain/entities/book.ts`, `BookQueryService.toListItems`, `loadListRelations`).
#[must_use]
pub fn book_json(spec: Spec<'_>) -> Value {
    let Spec {
        book,
        title,
        kind,
        year,
        classes,
    } = spec;
    json!({
        "id": book,
        "title": title,
        "description": format!("About {title}"),
        "cover": format!("https://cdn.example/{book}.webp"),
        "coverMetadata": cover_json(),
        "type": kind,
        "publication": year,
        "totalChapters": 12,
        "createdAt": "2024-05-06T07:08:09.000Z",
        "updatedAt": "2025-06-07T08:09:10.000Z",
        "authors": [{"id": OTOMO, "name": "Otomo", "biography": null}],
        "tags": [{"id": ACTION, "name": "Action", "description": null}],
        "sensitiveContent": sensitive_json(classes),
    })
}

/// A fixture book with the given fields.
#[must_use]
pub fn fixture(book: &str, title: &str, rest: (&str, u32, &[&str])) -> Value {
    let (kind, year, classes) = rest;
    book_json(Spec {
        book,
        title,
        kind,
        year,
        classes,
    })
}

/// The three books of a list: a safe manga of 1988, a violent manga of 1989 and a safe manhwa of
/// 2020.
#[must_use]
pub fn books() -> Vec<Value> {
    vec![
        fixture(AKIRA, "Akira", ("manga", 1988, &[])),
        fixture(BERSERK, "Berserk", ("manga", 1989, &["violence"])),
        fixture(CLAYMORE, "Claymore", ("manhwa", 2020, &[])),
    ]
}

/// A list answer: the `PageDto` of the api.
#[must_use]
pub fn page_json(data: &[Value], total: u32) -> Value {
    json!({"data": data, "metadata": {"total": total, "page": 1, "lastPage": 1}})
}

/// A details answer: the book in the envelope of `DataEnvelopeInterceptor`.
#[must_use]
pub fn details_json(book: &Value) -> Value {
    json!({"data": book, "meta": null, "links": null})
}

/// A 200 answer with a JSON body.
#[must_use]
pub fn taken(body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The session and the client of a start of the app on `server`.
///
/// # Panics
/// When a fixture cannot be set up, which fails the test.
#[must_use]
pub fn parts(server: &str) -> (Arc<Session>, Arc<Http>) {
    let address = ServerAddress::new(server).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let origin = address.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    (session, Arc::new(Http::build(config).expect("client")))
}

/// The settings of a fresh install on a temporary directory, with the sensitive-content value at
/// `value`. The directory lives as long as the process.
///
/// # Panics
/// When the directory cannot be made, which fails the test.
#[must_use]
pub fn settings(value: SensitiveContent) -> Arc<Settings> {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("settings.json");
    // Kept on disk so that the path stays valid for the whole test; the OS temp cleaner removes it.
    let _kept = dir.keep();
    let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    settings.set_sensitive_content(value).expect("value");
    Arc::new(settings)
}

/// The content object of a start of the app on `server`, over `database`, with sensitive
/// content shown so that the filters of the caller are the ones under test.
#[must_use]
pub fn started(server: &str, database: &Arc<Database>) -> Content {
    started_with(server, database, &settings(SensitiveContent::Shown))
}

/// The content object over `database` and the given settings.
#[must_use]
pub fn started_with(server: &str, database: &Arc<Database>, settings: &Arc<Settings>) -> Content {
    let (session, http) = parts(server);
    Content::build(Wiring {
        database: Arc::clone(database),
        session,
        http,
        settings: Arc::clone(settings),
    })
}

/// An empty in-memory store with the set of the crate.
///
/// # Panics
/// When the set does not migrate, which fails the test.
#[must_use]
pub fn store() -> Arc<Database> {
    Arc::new(in_memory_store(&[Content::set()]).expect("store"))
}

/// The address of a port nothing listens on.
///
/// # Panics
/// When no port can be bound, which fails the test.
#[must_use]
pub fn closed_port() -> String {
    // Leaked so the socket stays bound for the life of the process: dropping it would let a
    // parallel test be given the port, and the "closed" server would answer (#687, #748).
    let refused = Box::leak(Box::new(gatuno_testkit::RefusedPort::bind().expect("port")));
    refused.uri()
}

/// A `GET` of `route`.
#[must_use]
pub fn get(route: &str) -> MockBuilder {
    Mock::given(method("GET")).and(path(route))
}

/// Mounts an answer for the requests of `route`.
pub async fn serve(api: &HttpMock, route: MockBuilder, answer: ResponseTemplate) {
    route.respond_with(answer).mount(api.server()).await;
}

/// The requests the server got for `route`.
pub async fn requests(api: &HttpMock, route: &str) -> Vec<Request> {
    api.requests_to(route).await
}

/// How many requests the server got that are not the client's background health probe, which
/// arrives at a time the test does not control (#748).
pub async fn received(api: &HttpMock) -> usize {
    api.requests_without_probe().await.len()
}

/// A server that answers the health probe.
pub async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    serve(&api, get("/health/liveness"), ResponseTemplate::new(200)).await;
    api
}

/// A server with the three books of [`books`] on `GET /books`.
pub async fn server_with_books() -> HttpMock {
    let api = server().await;
    serve(&api, get("/books"), taken(&page_json(&books(), 3))).await;
    api
}
