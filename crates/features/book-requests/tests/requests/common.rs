//! What the tests share: the object over a server, the answers of the api, and the waits.

use std::future::Future;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gatuno_book_requests::domain::{Field, FormState, ListState, Load, Stage};
use gatuno_book_requests::{BookRequests, FormScreen, ListScreen, Wiring};
use gatuno_core::ServerAddress;
use gatuno_http::{Config, Http};
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_store::rusqlite::Connection;
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, Request, Respond, ResponseTemplate};
use gatuno_testkit::{
    FakeSecretStore, HttpMock, RefusedPort, block_on, in_memory_store, recorded_first,
    recorded_with,
};
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::watch;

/// Only reached when the code under test is broken: a wait that never ends becomes a failure.
pub const LIMIT: Duration = Duration::from_secs(30);

/// The first user.
pub const ANA: &str = "123e4567-e89b-12d3-a456-426614174000";
/// The second user.
pub const BRUNO: &str = "223e4567-e89b-12d3-a456-426614174000";
/// An access token that names [`ANA`].
pub const ANA_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
/// An access token that names [`BRUNO`].
pub const BRUNO_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";

/// The list route.
pub const MINE: &str = "/book-requests/me";
/// The creation route.
pub const CREATE: &str = "/book-requests";
/// The id the server gives a created request: a version 7 UUID of 2026-01-01T00:00:00Z.
pub const CREATED: &str = "019b76da-a800-7000-8000-000000000000";

/// The id of the request `number` of a list.
#[must_use]
pub fn uuid(number: usize) -> String {
    format!("019b0000-0000-7000-8000-{number:012}")
}

/// The request `number` of `user`, as `mapBookRequestToResponseDto` writes it.
///
/// # Panics
/// When the recorded answer has no such field.
#[must_use]
pub fn entry(user: &str, number: usize) -> Value {
    recorded_first(
        "requests",
        &json!({
            "id": uuid(number),
            "userId": user,
            "title": format!("Book {number}"),
            "url": format!("https://books.example/{number}"),
            "reason": null,
            "status": "PENDING",
            "adminId": null,
            "rejectionMessage": null,
            "createdAt": "2025-12-31T23:59:59.999Z",
            "updatedAt": "2025-12-31T23:59:59.999Z",
        }),
    )
    .expect("recorded")
}

/// The requests `numbers` of [`ANA`].
#[must_use]
pub fn entries(numbers: impl IntoIterator<Item = usize>) -> Vec<Value> {
    numbers
        .into_iter()
        .map(|number| entry(ANA, number))
        .collect()
}

/// A 200 with a bare array, as the api answers the list.
#[must_use]
pub fn listed(entries: &[Value]) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(entries)
}

/// The 201 of a creation.
///
/// # Panics
/// When the recorded answer has no such field.
#[must_use]
pub fn created() -> ResponseTemplate {
    let body = recorded_with("request-created", &json!({"id": CREATED}));
    ResponseTemplate::new(201).set_body_json(body.expect("recorded"))
}

/// The page a request asks for.
#[must_use]
pub fn page_of(request: &Request) -> usize {
    let mut pairs = request.url.query_pairs();
    let page = pairs.find(|(key, _)| key == "page");
    page.map_or(0, |(_, value)| value.parse().unwrap_or(0))
}

/// Mounts the answer to a `GET` of the list. The answer mounted first wins until it runs out.
pub async fn serve_list(api: &HttpMock, answer: impl Respond + 'static) {
    let mock = Mock::given(method("GET")).and(path(MINE));
    mock.respond_with(answer).mount(api.server()).await;
}

/// [`serve_list`] for one request only.
pub async fn serve_list_once(api: &HttpMock, answer: impl Respond + 'static) {
    let mock = Mock::given(method("GET")).and(path(MINE));
    let once = mock.respond_with(answer).up_to_n_times(1);
    once.mount(api.server()).await;
}

/// Mounts the answer to a creation.
pub async fn serve_create(api: &HttpMock, answer: impl Respond + 'static) {
    let mock = Mock::given(method("POST")).and(path(CREATE));
    mock.respond_with(answer).mount(api.server()).await;
}

/// Runs a test.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
pub fn run(test: impl Future<Output = ()>) {
    block_on(test).expect("runtime");
}

/// Waits until `now` answers `true`.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
pub async fn eventually(mut now: impl AsyncFnMut() -> bool) {
    let started = Instant::now();
    while !now().await {
        assert!(started.elapsed() < LIMIT, "in time");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// An empty in-memory store with the set of the crate.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
#[must_use]
pub fn store() -> Arc<Database> {
    Arc::new(in_memory_store(&[BookRequests::set()]).expect("store"))
}

/// One run of the app: the object, its session and its store.
#[derive(Debug)]
pub struct App {
    /// The address of the server.
    pub server: String,
    /// The session.
    pub session: Arc<Session>,
    /// The object under test.
    pub requests: BookRequests,
    /// The store.
    pub database: Arc<Database>,
}

/// A session on `server` over `secrets`, signed in when there is a token, and its client.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
#[must_use]
pub fn parts(
    server: &str,
    secrets: Arc<dyn SecretStore>,
    token: Option<&str>,
) -> (Arc<Session>, Arc<Http>) {
    let address = ServerAddress::new(server).expect("address");
    let origin = address.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    if let Some(token) = token {
        sign_in(&session, server, token);
    }
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    (session, Arc::new(Http::build(config).expect("client")))
}

/// Signs the user of `token` in.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
pub fn sign_in(session: &Session, server: &str, token: &str) {
    let address = ServerAddress::new(server).expect("address");
    let origin = address.origin().clone();
    let held = Credentials::new(origin, Token::new(token), Token::new("refresh"));
    session.store_sign_in(held).expect("signed in");
}

impl App {
    /// A run on `server` over `database`, with the user of `token`.
    #[must_use]
    pub fn start(server: &str, database: &Arc<Database>, token: Option<&str>) -> Self {
        let (session, http) = parts(server, Arc::new(FakeSecretStore::new()), token);
        let wiring = Wiring {
            database: Arc::clone(database),
            session: Arc::clone(&session),
            http,
            runtime: Handle::current(),
        };
        Self {
            server: server.to_owned(),
            session,
            requests: BookRequests::build(wiring),
            database: Arc::clone(database),
        }
    }

    /// A run on `api` with an empty store and [`ANA`] signed in.
    #[must_use]
    pub fn on(api: &HttpMock) -> Self {
        Self::start(&api.uri(), &store(), Some(ANA_TOKEN))
    }

    /// The next run of the app over the same store, with the server down.
    #[must_use]
    pub fn offline(&self, token: Option<&str>) -> Self {
        Self::start(&closed_port(), &self.database, token)
    }

    /// Signs the user of `token` in.
    ///
    /// # Panics
    /// When a fixture or a wait fails, which fails the test.
    pub fn sign_in(&self, token: &str) {
        sign_in(&self.session, &self.server, token);
    }

    /// The owner of each saved row.
    ///
    /// # Panics
    /// When a fixture or a wait fails, which fails the test.
    #[must_use]
    pub fn owners(&self) -> Vec<String> {
        owners_in(&self.database.connection())
    }
}

fn owners_in(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare("SELECT user_id FROM book_requests_saved")
        .expect("statement");
    let found = statement.query_map([], |row| row.get(0)).expect("rows");
    found.map(|row| row.expect("row")).collect()
}

/// The address of a port nothing listens on. It is leaked so it stays bound (#687, #748).
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
#[must_use]
pub fn closed_port() -> String {
    Box::leak(Box::new(RefusedPort::bind().expect("port"))).uri()
}

/// Waits until a watched state is as `wanted` says, and gives it.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
pub async fn until<T: Clone + Send + Sync>(
    mut state: watch::Receiver<T>,
    wanted: impl FnMut(&T) -> bool + Send,
) -> T {
    let found = tokio::time::timeout(LIMIT, state.wait_for(wanted)).await;
    found.expect("in time").expect("the screen is open").clone()
}

/// The state of a list once nothing loads.
pub async fn settled(list: &ListScreen) -> ListState {
    let idle = |state: &ListState| {
        !matches!(
            state.load,
            Load::Loading | Load::Refreshing | Load::LoadingMore
        )
    };
    until(list.watch(), idle).await
}

/// The state of a list after a command that loads: it waits for the load to start and to end.
///
/// # Panics
/// When a fixture or a wait fails, which fails the test.
pub async fn after(list: &ListScreen, command: impl FnOnce(&ListScreen) + Send) -> ListState {
    let mut state = list.watch();
    state.borrow_and_update();
    command(list);
    let started = tokio::time::timeout(LIMIT, state.changed()).await;
    started.expect("in time").expect("the screen is open");
    settled(list).await
}

/// The titles of a list.
#[must_use]
pub fn titles(state: &ListState) -> Vec<&str> {
    let requests = state.requests.iter();
    requests.map(|request| request.title.as_str()).collect()
}

/// Fills a form with valid values.
pub fn fill(form: &FormScreen) {
    form.set(Field::Title, "  Akira ");
    form.set(Field::Url, " https://books.example/akira ");
}

/// The state of a form once its submit ended.
pub async fn answered(form: &FormScreen) -> FormState {
    until(form.watch(), |state| {
        state.stage == Stage::Sent || state.error.is_some()
    })
    .await
}

type Gate = Arc<(Mutex<bool>, Condvar)>;

/// An answer the test holds back.
#[derive(Debug)]
pub struct Held {
    answer: ResponseTemplate,
    arrived: Mutex<Sender<()>>,
    gate: Gate,
}

/// The test's side of a [`Held`] answer.
#[derive(Debug)]
pub struct Hold {
    arrived: Arc<Mutex<Receiver<()>>>,
    gate: Gate,
}

/// An answer that is held back, and the handle that lets it go.
#[must_use]
pub fn held(answer: ResponseTemplate) -> (Held, Hold) {
    let (told, arrived) = channel();
    let gate: Gate = Arc::default();
    let held = Held {
        answer,
        arrived: Mutex::new(told),
        gate: Arc::clone(&gate),
    };
    let arrived = Arc::new(Mutex::new(arrived));
    (held, Hold { arrived, gate })
}

impl Respond for Held {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        let told = self.arrived.lock().unwrap_or_else(PoisonError::into_inner);
        told.send(()).ok();
        drop(told);
        wait_for(&self.gate);
        self.answer.clone()
    }
}

/// Blocks until the gate opens. The limit only ends a test that never opens it.
pub fn wait_for(gate: &(Mutex<bool>, Condvar)) {
    let (open, opened) = gate;
    let shut = open.lock().unwrap_or_else(PoisonError::into_inner);
    drop(opened.wait_timeout_while(shut, LIMIT, |open| !*open));
}

/// Opens a gate.
pub fn open(gate: &(Mutex<bool>, Condvar)) {
    *gate.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
    gate.1.notify_all();
}

impl Hold {
    /// Waits until the server holds a request.
    ///
    /// # Panics
    /// When a fixture or a wait fails, which fails the test.
    pub async fn arrived(&self) {
        let arrived = Arc::clone(&self.arrived);
        let waiting = tokio::task::spawn_blocking(move || next(&arrived));
        waiting.await.expect("waited").expect("a request came");
    }

    /// Lets the answer go.
    pub fn release(&self) {
        open(&self.gate);
    }
}

fn next(arrived: &Mutex<Receiver<()>>) -> Result<(), RecvTimeoutError> {
    let arrived = arrived.lock().unwrap_or_else(PoisonError::into_inner);
    arrived.recv_timeout(LIMIT)
}
