//! What the tests of the automatic download share.
//!
//! The real `gatuno-http` over the scripted transport of `test-support`, which answers the
//! GraphQL request of the check from a shelf the test fills and records it, the real
//! `gatuno-session` over the fake secret store, the in-memory store, and a catalog the test fills.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use gatuno_core::{BookId, ChapterId, ServerAddress, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_downloads::{
    AutoDownload, AutoPorts, DeviceSignals, DiskFiles, Downloads, HttpListing, HttpReach, Ledger,
    Ports, Scopes, SessionScopes, SessionStanding, Standing, Standings, StoredLedger,
    StoredRecords,
};
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore};
use http::{HeaderMap, StatusCode};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::sync::oneshot;

use super::{Library, Pins, Users, book, chapter, store, user};

/// The server of the tests.
pub const API: &str = "https://gatuno.example";

/// What a chapter is, on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scraping {
    /// The server has its content.
    Ready,
    /// The server is still scraping it.
    Running,
}

/// How a book answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolver {
    /// Its chapters resolve.
    Works,
    /// Its chapters resolver fails: `null`, with an error beside.
    Fails,
    /// The first chapter of the list failed to resolve: `null` in its place, with an error
    /// beside.
    NullElement,
}

#[derive(Debug, Default)]
struct Shelf {
    chapters: HashMap<String, Vec<(ChapterId, Scraping)>>,
    /// The language of a chapter, English when it is not listed here.
    languages: HashMap<String, &'static str>,
    broken: Vec<String>,
    holes: Vec<String>,
    asked: Vec<Vec<String>>,
}

/// What a test does while the server answers a request.
type Hook = Box<dyn Fn() + Send + Sync>;

/// The chapters of each book as the server lists them, and the requests it got.
#[derive(Default)]
pub struct Server {
    shelf: Mutex<Shelf>,
    hook: Mutex<Option<Hook>>,
    gate: Mutex<Option<oneshot::Receiver<()>>>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Server").finish_non_exhaustive()
    }
}

impl Server {
    /// Lists `chapters` under `book`, replacing what it listed.
    pub fn list(&self, book: &BookId, chapters: &[(u32, Scraping)]) {
        let listed = chapters
            .iter()
            .map(|(number, state)| (chapter(*number), *state))
            .collect();
        self.held()
            .chapters
            .insert(book.as_str().to_owned(), listed);
    }

    /// Says that chapter `number` is in `language`.
    pub fn speak(&self, number: u32, language: &'static str) {
        self.held()
            .languages
            .insert(chapter(number).as_str().to_owned(), language);
    }

    /// Makes the chapters resolver of a book work or fail.
    pub fn resolve(&self, book: &BookId, resolver: Resolver) {
        let mut held = self.held();
        held.broken.retain(|each| each != book.as_str());
        held.holes.retain(|each| each != book.as_str());
        let name = || book.as_str().to_owned();
        held.broken.extend((resolver == Resolver::Fails).then(name));
        held.holes
            .extend((resolver == Resolver::NullElement).then(name));
    }

    /// Runs `hook` when the server gets a request, after it read it and before it answers.
    pub fn during(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self.hook.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(hook));
    }

    /// Holds the answer of the request that runs until `gate` is signalled or dropped. For a hook
    /// that starts a task the request must not overtake.
    pub fn hold_until(&self, gate: oneshot::Receiver<()>) {
        *self.gate.lock().unwrap_or_else(PoisonError::into_inner) = Some(gate);
    }

    fn take_gate(&self) -> Option<oneshot::Receiver<()>> {
        self.gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// The books each request asked for, in order.
    #[must_use]
    pub fn asked(&self) -> Vec<Vec<String>> {
        self.held().asked.clone()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Shelf> {
        self.shelf.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records a request and reads the rows of the books it asked for.
    fn rows(&self, ids: &[String]) -> Vec<Value> {
        let mut held = self.held();
        held.asked.push(ids.to_vec());
        let found = ids.iter().filter_map(|ident| row(&held, ident)).collect();
        drop(held);
        found
    }

    fn answer(&self, request: &SentRequest) -> Value {
        let body: Value = request
            .body
            .as_ref()
            .and_then(|bytes| serde_json::from_slice(bytes).ok())
            .unwrap_or(Value::Null);
        let ids: Vec<String> = body["variables"]["filter"]["ids"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|each| each.as_str().map(str::to_owned))
            .collect();
        self.hook
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .for_each(|hook| hook());
        let rows = self.rows(&ids);
        let errors = rows
            .iter()
            .any(|each| each["chapters"].is_null() || has_hole(each))
            .then(|| json!([{"message": "chapters failed"}]));
        json!({"data": {"books": {"data": rows}}, "errors": errors})
    }
}

fn has_hole(row: &Value) -> bool {
    row["chapters"]["data"]
        .as_array()
        .is_some_and(|data| data.iter().any(Value::is_null))
}

fn row(shelf: &Shelf, ident: &str) -> Option<Value> {
    let listed = shelf.chapters.get(ident)?;
    if shelf.broken.iter().any(|each| each == ident) {
        return Some(json!({"id": ident, "chapters": null}));
    }
    let hole = shelf.holes.iter().any(|each| each == ident);
    let data: Vec<Value> = hole
        .then_some(Value::Null)
        .into_iter()
        .chain(listed.iter().skip(usize::from(hole)).map(|(each, state)| {
            let status = match state {
                Scraping::Ready => "READY",
                Scraping::Running => "PROCESS",
            };
            let language = shelf.languages.get(each.as_str()).copied().unwrap_or("en");
            json!({"id": each.as_str(), "scrapingStatus": status, "languageCode": language})
        }))
        .collect();
    Some(json!({"id": ident, "chapters": {"data": data}}))
}

fn wire(body: &Value) -> WireResponse {
    let mut headers = HeaderMap::new();
    headers.insert("content-type", "application/json".parse().expect("header"));
    WireResponse {
        status: StatusCode::OK,
        headers,
        body: Bytes::from(body.to_string()),
    }
}

/// A standing that is always ready, for a test whose session is the `Users` of the test.
#[derive(Debug)]
struct Ready;

impl Standings for Ready {
    fn standing(&self) -> Standing {
        Standing::Ready
    }
}

/// What a test chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    /// A user is signed in.
    SignedIn,
    /// Nobody is.
    SignedOut,
}

/// Whether a server is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Address {
    /// It is.
    Set,
    /// It is not.
    Missing,
}

/// Everything a test touches.
#[derive(Debug)]
pub struct Check {
    /// The object under test.
    pub auto: Arc<AutoDownload>,
    /// The downloads object whose queue it fills.
    pub downloads: Arc<Downloads>,
    /// The ledger.
    pub ledger: Arc<dyn Ledger>,
    /// The client.
    pub http: Arc<Http>,
    /// The device whose lifecycle the test changes.
    pub device: Arc<Device>,
    /// The server.
    pub server: Arc<Server>,
    /// The catalog the downloads object looks books up in.
    pub library: Arc<Library>,
    /// The users of the test, when it chose them.
    pub users: Option<Arc<Users>>,
    /// The pins the queue made.
    pub pins: Arc<Pins>,
    /// The download directory.
    pub directory: TempDir,
}

fn session_of(sign: Sign) -> Arc<Session> {
    let auth = match sign {
        Sign::SignedIn => TestAuth::SignedIn {
            user_id: user('1'),
            roles: Vec::new(),
            expires_at: 4_000_000_000,
        },
        Sign::SignedOut => TestAuth::SignedOut,
    };
    let origin = ServerAddress::new(API).expect("address").origin().clone();
    let secrets = Arc::new(FakeSecretStore::new());
    Arc::new(Session::with_auth_state(secrets, origin, &auth).expect("session"))
}

fn device_on() -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Unmetered,
        can_authenticate: CanAuthenticate::Nothing,
    };
    Arc::new(Device::with_port(
        Arc::new(FakeBiometricPrompt::default()),
        start,
    ))
}

/// The answer, once the gate the hook set, if any, is open.
async fn replied(
    answer: WireResponse,
    gate: Option<oneshot::Receiver<()>>,
) -> Result<WireResponse, TransportFailure> {
    if let Some(gate) = gate {
        // A dropped sender opens it too: the task ended, and the test tells why.
        gate.await.ok();
    }
    Ok(answer)
}

fn http_over(session: &Arc<Session>, address: Address, server: &Arc<Server>) -> Arc<Http> {
    let address = (address == Address::Set).then(|| ServerAddress::new(API).expect("address"));
    let config = Config::new(Arc::clone(session), address, "device-1");
    let answers = Arc::clone(server);
    Arc::new(Http::with_reachability(
        config,
        Reachability::Reachable,
        move |request| -> ReplyFuture {
            let body = answers.answer(&request);
            Box::pin(replied(wire(&body), answers.take_gate()))
        },
    ))
}

/// A signed-in session, a server and a book listed: the usual test.
///
/// # Panics
/// When a fixture cannot be set up, which fails the test.
#[must_use]
pub fn check() -> Check {
    build(Sign::SignedIn, Address::Set, None)
}

/// A check over the choices of a test; `users` replaces the scopes of the session, and the
/// standing is then ready.
///
/// # Panics
/// When a fixture cannot be set up, which fails the test.
#[must_use]
pub fn build(sign: Sign, address: Address, users: Option<Arc<Users>>) -> Check {
    let server = Arc::new(Server::default());
    let session = session_of(sign);
    let http = http_over(&session, address, &server);
    let (scopes, standings) = identity(users.as_ref(), &session, &http);
    let queue = queue_over(&scopes);
    let device = device_on();
    let ledger: Arc<dyn Ledger> = Arc::new(StoredLedger::new(
        Arc::clone(&queue.database),
        Arc::clone(&scopes),
    ));
    let ports = ports_over((&ledger, &scopes), (&http, &device), standings);
    Check {
        auto: Arc::new(AutoDownload::new(Arc::clone(&queue.downloads), ports)),
        downloads: queue.downloads,
        ledger,
        http,
        device,
        server,
        library: queue.library,
        users,
        pins: queue.pins,
        directory: queue.directory,
    }
}

/// The scopes and the standing: the `Users` of the test and a standing that is ready, or the
/// real session.
fn identity(
    users: Option<&Arc<Users>>,
    session: &Arc<Session>,
    http: &Arc<Http>,
) -> (Arc<dyn Scopes>, Arc<dyn Standings>) {
    users.map_or_else(
        || real_identity(session, http),
        |chosen| (Arc::<Users>::clone(chosen), Arc::new(Ready)),
    )
}

fn real_identity(
    session: &Arc<Session>,
    http: &Arc<Http>,
) -> (Arc<dyn Scopes>, Arc<dyn Standings>) {
    (
        Arc::new(SessionScopes::new(Arc::clone(session))),
        Arc::new(SessionStanding::new(Arc::clone(session), Arc::clone(http))),
    )
}

fn ports_over(
    (ledger, scopes): (&Arc<dyn Ledger>, &Arc<dyn Scopes>),
    (http, device): (&Arc<Http>, &Arc<Device>),
    standings: Arc<dyn Standings>,
) -> AutoPorts {
    AutoPorts {
        ledger: Arc::clone(ledger),
        listing: Arc::new(HttpListing::new(Arc::clone(http))),
        standings,
        signals: Arc::new(DeviceSignals::new(Arc::clone(device), Arc::clone(http))),
        scopes: Arc::clone(scopes),
        reach: Arc::new(HttpReach::new(Arc::clone(http))),
    }
}

/// The downloads object over a store, a catalog and a directory of its own.
struct Queue {
    downloads: Arc<Downloads>,
    database: Arc<gatuno_store::Database>,
    library: Arc<Library>,
    pins: Arc<Pins>,
    directory: TempDir,
}

fn queue_over(scopes: &Arc<dyn Scopes>) -> Queue {
    let database = store();
    let library = Library::new(2);
    let pins = Arc::new(Pins::default());
    let directory = tempfile::tempdir().expect("directory");
    let downloads = Arc::new(Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(
            Arc::clone(&database),
            Arc::clone(scopes),
        )),
        catalog: Arc::<Library>::clone(&library),
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::<Pins>::clone(&pins),
    }));
    Queue {
        downloads,
        database,
        library,
        pins,
        directory,
    }
}

impl Check {
    /// Lists chapters on the server and in the cache of the device, under `AKIRA`-like `book`.
    pub fn publish(&self, book: &BookId, chapters: &[(u32, Scraping)]) {
        self.server.list(book, chapters);
        let numbers: Vec<ChapterId> = chapters
            .iter()
            .map(|(number, _)| chapter(*number))
            .collect();
        self.library.shelve(book, &numbers);
    }
}

/// A book of the fixtures by number: `numbered(1)` and `numbered(2)` are two books.
///
/// # Panics
/// Never: the text is a valid id.
#[must_use]
pub fn numbered(number: u32) -> BookId {
    book(&format!("123e4567-e89b-12d3-a456-{number:012}"))
}

/// An account of the fixtures, for a test that signs in as another.
#[must_use]
pub fn account(tail: char) -> UserId {
    user(tail)
}
