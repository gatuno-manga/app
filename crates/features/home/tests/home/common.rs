//! The home object over real parts, and the fixtures its tests share.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_content::{ChapterKind, Content, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, ServerAddress, UserId};
use gatuno_home::domain::{Section, State, Status};
use gatuno_home::{Home, Screen, Wiring};
use gatuno_http::{Config, Http};
use gatuno_preferences::{SensitiveContent, Settings};
use gatuno_progress::{Progress, Save, Target};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path, query_param};
use gatuno_testkit::wiremock::{Mock, Request, Respond, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, in_memory_store, recorded_with};
use serde_json::{Value, json};
use tokio::runtime::Handle;

/// A first user.
pub const ADA: &str = "aaaaaaaa-0000-4000-8000-000000000001";
/// A second user.
pub const BOB: &str = "bbbbbbbb-0000-4000-8000-000000000002";

/// The id of book `number`.
pub fn book(number: u32) -> BookId {
    BookId::new(&format!("b0000000-0000-4000-8000-{number:012}")).expect("id")
}

/// Runs a scenario on a runtime.
pub fn run<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

/// A book as `GET /books` sends it: safe, or with the sensitive-content `classes` named.
pub fn book_json(number: u32, classes: &[&str]) -> Value {
    let class = |name: &&str| json!({"id": format!("sc-{name}"), "name": name, "weight": 2});
    recorded_with(
        "book",
        &json!({
            "id": book(number).as_str(), "title": format!("Book {number}"),
            "description": format!("About book {number}"),
            "cover": format!("https://cdn.example/{number}.webp"),
            "coverMetadata": {"width": 300, "height": 450, "sizeBytes": 1234},
            "type": "manga", "publication": 1988, "totalChapters": 12,
            "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
            "authors": [], "tags": [],
            "sensitiveContent": classes.iter().map(class).collect::<Vec<_>>(),
        }),
    )
    .expect("recorded")
}

/// The safe books `first..=last`.
pub fn safe(first: u32, last: u32) -> Vec<Value> {
    (first..=last)
        .map(|number| book_json(number, &[]))
        .collect()
}

fn page_json(data: &[Value]) -> Value {
    let total = u32::try_from(data.len()).expect("count");
    recorded_with(
        "books",
        &json!({"data": data, "metadata": {"total": total, "page": 1, "lastPage": 1}}),
    )
    .expect("recorded")
}

/// A server that answers the health probe.
pub async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    mount(&api, "/health/liveness", ResponseTemplate::new(200)).await;
    api
}

/// Mounts an answer for the `GET` of `route`.
pub async fn mount(api: &HttpMock, route: &str, answer: ResponseTemplate) {
    let mock = Mock::given(method("GET")).and(path(route));
    mock.respond_with(answer).mount(api.server()).await;
}

/// Mounts the list ordered by `order_by` (`updatedAt` or `createdAt`).
pub async fn serve_list(api: &HttpMock, order_by: &str, books: &[Value]) {
    let answer = ResponseTemplate::new(200).set_body_json(page_json(books));
    let mock = Mock::given(method("GET"))
        .and(path("/books"))
        .and(query_param("orderBy", order_by));
    mock.respond_with(answer).mount(api.server()).await;
}

/// The two lists of the home: latest updates (`updatedAt`) and recently added (`createdAt`).
pub async fn serve_lists(api: &HttpMock, latest: &[Value], recent: &[Value]) {
    serve_list(api, "updatedAt", latest).await;
    serve_list(api, "createdAt", recent).await;
}

/// Mounts the details of `book`.
pub async fn serve_details(api: &HttpMock, book: &Value) {
    let text = book["id"].as_str().expect("id").to_owned();
    mount(
        api,
        &format!("/books/{text}"),
        ResponseTemplate::new(200).set_body_json(book),
    )
    .await;
}

/// `GET /books?ids=` of the api: the books asked for that it has, by creation date and not in the
/// order asked for, at most `limit` of them (10 when the request says none).
struct ByIds {
    books: Vec<Value>,
    delay: Duration,
}

/// The ids a request asks for; none for a request of a list.
pub fn ids_of(request: &Request) -> Vec<String> {
    let pairs = request.url.query_pairs();
    pairs
        .filter(|(key, _)| key == "ids")
        .map(|(_, value)| value.into_owned())
        .collect()
}

impl Respond for ByIds {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let ids = ids_of(request);
        let limit = request.url.query_pairs().find(|(key, _)| key == "limit");
        let limit = limit.map_or(10, |(_, value)| value.parse().expect("limit"));
        let asked = |each: &&Value| ids.iter().any(|text| each["id"] == text.as_str());
        let found = self.books.iter().filter(asked).cloned();
        let page: Vec<Value> = found.take(limit).collect();
        ResponseTemplate::new(200)
            .set_body_json(page_json(&page))
            .set_delay(self.delay)
    }
}

/// Mounts the books by ids: the server has `books`.
pub async fn serve_by_ids(api: &HttpMock, books: &[Value]) {
    serve_by_ids_after(api, books, Duration::ZERO).await;
}

/// As [`serve_by_ids`], each answer `delay` after its request.
pub async fn serve_by_ids_after(api: &HttpMock, books: &[Value], delay: Duration) {
    let answer = ByIds {
        books: books.to_vec(),
        delay,
    };
    by_ids_answer(api, answer).await;
}

/// Makes the request by ids fail with `status`. A 429 asks for a wait longer than the client
/// takes, so it is not sent again.
pub async fn fail_by_ids(api: &HttpMock, status: u16) {
    let answer = ResponseTemplate::new(status).insert_header("Retry-After", "60");
    by_ids_answer(api, answer).await;
}

async fn by_ids_answer(api: &HttpMock, answer: impl Respond + 'static) {
    let with_ids = |request: &Request| !ids_of(request).is_empty();
    let mock = Mock::given(method("GET")).and(path("/books")).and(with_ids);
    mock.respond_with(answer).mount(api.server()).await;
}

/// How many requests the server got for the lists.
pub async fn list_requests(api: &HttpMock) -> usize {
    let requests = api.requests_to("/books").await;
    requests
        .iter()
        .filter(|each| ids_of(each).is_empty())
        .count()
}

/// The ids of each request for the books of continue reading.
pub async fn row_requests(api: &HttpMock) -> Vec<Vec<String>> {
    let requests = api.requests_to("/books").await;
    requests
        .iter()
        .map(ids_of)
        .filter(|ids| !ids.is_empty())
        .collect()
}

/// What outlives a restart of the app: the store, the settings and the auth state.
#[derive(Debug, Clone)]
pub struct Kept {
    /// The store.
    pub database: Arc<Database>,
    /// The settings.
    pub settings: Arc<Settings>,
}

impl Kept {
    /// A fresh device whose sensitive-content value is `value`.
    pub fn new(value: SensitiveContent) -> Self {
        let sets = [Content::set(), Progress::set()];
        let dir = tempfile::tempdir().expect("dir");
        let file = dir.path().join("settings.json");
        let _kept = dir.keep();
        let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
        settings.set_sensitive_content(value).expect("value");
        Self {
            database: Arc::new(in_memory_store(&sets).expect("store")),
            settings: Arc::new(settings),
        }
    }
}

/// Everything a test touches.
pub struct Rig {
    /// The session.
    pub session: Arc<Session>,
    /// The client.
    pub http: Arc<Http>,
    /// The content object.
    pub content: Arc<Content>,
    /// Reading progress, over the same store and session.
    pub progress: Arc<Progress>,
    /// The settings.
    pub settings: Arc<Settings>,
    /// The object under test.
    pub home: Home,
    /// The server the client was built for.
    pub server: ServerAddress,
}

impl std::fmt::Debug for Rig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Rig")
    }
}

/// The access token of `user`, as the session reads it.
fn token_of(user: &str) -> Token {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let payload = json!({"sub": user, "roles": [], "exp": u64::MAX});
    Token::new(format!(
        "{}.{}.sig",
        part(&json!({"alg": "none"})),
        part(&payload)
    ))
}

/// The session and the client of a start of the app on `server`, nobody signed in.
fn client(server: &str) -> (Arc<Session>, Arc<Http>, ServerAddress) {
    let address = ServerAddress::new(server).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let origin = address.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address.clone()), "device-1");
    (
        session,
        Arc::new(Http::build(config).expect("client")),
        address,
    )
}

impl Rig {
    /// A home over a client for `server`, on `kept`, with nobody signed in.
    pub fn over(server: &str, kept: &Kept) -> Self {
        let (session, http, address) = client(server);
        let database = &kept.database;
        let progress = Arc::new(Progress::build(Arc::clone(database), Arc::clone(&session)));
        let content = Arc::new(Content::build(ContentWiring {
            database: Arc::clone(database),
            session: Arc::clone(&session),
            http: Arc::clone(&http),
            settings: Arc::clone(&kept.settings),
        }));
        let home = Home::build(Wiring {
            content: Arc::clone(&content),
            progress: Arc::clone(&progress),
            session: Arc::clone(&session),
            http: Arc::clone(&http),
            runtime: Handle::current(),
        });
        Self {
            session,
            http,
            content,
            progress,
            settings: Arc::clone(&kept.settings),
            home,
            server: address,
        }
    }

    /// Signs `user` in: the auth state changes, as after a sign-in.
    pub fn sign_in(&self, user: &str) {
        let held = Credentials::new(
            self.server.origin().clone(),
            token_of(user),
            Token::new("refresh"),
        );
        self.session.store_sign_in(held).expect("stored");
    }

    /// Signs the user out: the one step of the sign-out sequence that changes the auth state.
    pub fn sign_out(&self) {
        self.session.detach().cleared().expect("cleared");
    }

    /// Saves the progress of the signed-in user on a chapter of `number`.
    pub fn read(&self, number: u32, chapter: u32) {
        let save = Save {
            target: Target {
                book: book(number),
                chapter: ChapterId::new(&format!("c0000000-0000-4000-8000-{chapter:012}"))
                    .expect("id"),
                kind: ChapterKind::Image,
                total_pages: Some(5),
            },
            page: 1,
            furthest: 1,
        };
        self.progress
            .save(&self.progress.scope(), &save)
            .expect("saved");
    }

    /// The details of `book`, cached: a book this device has seen.
    pub async fn see(&self, number: u32) {
        self.content
            .book_details(&book(number))
            .await
            .expect("seen");
    }

    /// The signed-in user reads book `number`, which the server has and this device has seen.
    pub async fn reads(&self, api: &HttpMock, number: u32) {
        serve_details(api, &book_json(number, &[])).await;
        self.see(number).await;
        self.read(number, number);
    }
}

/// As [`Rig::reads`] for each of `numbers`, in order.
pub async fn reads_all(rig: &Rig, api: &HttpMock, numbers: &[u32]) {
    for number in numbers.iter().copied() {
        rig.reads(api, number).await;
    }
}

/// The user id of a text.
pub fn user(text: &str) -> UserId {
    UserId::new(text).expect("id")
}

/// The state once `wanted` holds.
///
/// # Panics
///
/// When it does not in 10 seconds.
pub async fn until(screen: &Screen, wanted: impl Fn(&State) -> bool) -> State {
    let mut states = screen.watch();
    let found = tokio::time::timeout(Duration::from_secs(10), states.wait_for(wanted))
        .await
        .expect("the state comes")
        .expect("the screen is alive");
    found.clone()
}

/// The state once no section is loading.
pub async fn settled(screen: &Screen) -> State {
    until(screen, |state| {
        let sections = [
            &state.featured,
            &state.latest_updates,
            &state.recently_added,
            &state.continue_reading,
        ];
        let loading =
            |section: &&Section| section.visibility == gatuno_home::domain::Visibility::Loading;
        sections.iter().all(|each| !loading(each)) && state.status != Status::Loading
    })
    .await
}

/// The titles of the books of a section.
pub fn titles(section: &Section) -> Vec<String> {
    section
        .books
        .iter()
        .map(|each| each.title.clone())
        .collect()
}

/// The titles `Book first` to `Book last`.
pub fn numbered(first: u32, last: u32) -> Vec<String> {
    (first..=last)
        .map(|number| format!("Book {number}"))
        .collect()
}

/// The titles of the books `numbers`.
pub fn named(numbers: &[u32]) -> Vec<String> {
    numbers
        .iter()
        .map(|number| format!("Book {number}"))
        .collect()
}
