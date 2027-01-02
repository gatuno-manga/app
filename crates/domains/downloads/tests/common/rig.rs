//! The whole transfer over real parts.
//!
//! `gatuno-http` and `gatuno-session` against a mock server, `content` for the manifests, the
//! disk for the files, and the in-memory store for the records. A port a test needs to control
//! (the disk, the connection) is replaced by a fake.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gatuno_content::{Content, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, ServerAddress};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_downloads::{
    ByteCount, ContentManifests, DevicePolicy, DiskFiles, DiskSink, Downloads, Drained, Engine,
    Gear, HttpNetwork, HttpReach, Kinds, Limits, Manifests, Network, Ports, Reach, Request, Scopes,
    Selection, SessionScopes, Sink, State, StoredRecords,
};
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_preferences::{SensitiveContent, Settings};
use gatuno_session::{Session, TestAuth};
use gatuno_store::Database;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, HttpMock, recorded_with};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::fakes::{Meddled, Mode, Observed, Writing};
use super::refusing::{Refusals, Refusing};
use super::{AKIRA, Library, Pins, Users, book, chapter, store};

/// The limits of a test: no wait between tries, a short one after
/// "too many requests", no room to keep free, a file that is silent for
/// five seconds fails its try.
#[must_use]
pub fn quick() -> Limits {
    Limits {
        retry_delay: Duration::ZERO,
        hold_first: Duration::from_millis(20),
        file_receive: Duration::from_secs(5),
        min_free: ByteCount::new(0),
        ..Limits::default()
    }
}

/// What an earlier start left: the store, the chapters the server lists, the directory.
#[derive(Debug)]
pub struct Before {
    /// The store.
    pub database: Arc<Database>,
    /// The library.
    pub library: Arc<Library>,
    /// The download directory.
    pub directory: TempDir,
}

/// How long a [`Scripted`] server takes to answer: requests of one moment are on their way together.
pub const LATENCY: Duration = Duration::from_millis(50);

/// A server with no socket, so that it can run on a paused clock.
pub trait Scripted: Send + Sync + std::fmt::Debug {
    /// What it answers to a request, or how the connection failed.
    ///
    /// # Errors
    /// [`TransportFailure`] when the test wants no answer.
    fn answer(&self, sent: &SentRequest) -> Result<WireResponse, TransportFailure>;
}

/// What a test chooses.
#[derive(Debug)]
pub struct Setup {
    /// The server, as a base URI.
    pub api: String,
    /// A server in the place of the one at `api`.
    pub scripted: Option<Arc<dyn Scripted>>,
    /// The limits.
    pub limits: Limits,
    /// A fault of the disk.
    pub fault: Option<Mode>,
    /// A disk of the test, whose fault is its own.
    pub sink: Option<Arc<dyn Sink>>,
    /// A connection of the test.
    pub reach: Option<Arc<dyn Reach>>,
    /// Manifests of the test.
    pub manifests: Option<Arc<dyn Manifests>>,
    /// A server of the test.
    pub network: Option<Arc<dyn Network>>,
    /// An earlier start.
    pub before: Option<Before>,
    /// The book types of the test.
    pub kinds: Option<Arc<dyn Kinds>>,
    /// The network the device starts on.
    pub network_kind: NetworkKind,
    /// The user of the session, which the test changes; the session of the app when `None`.
    pub users: Option<Arc<Users>>,
    /// What the store refuses.
    pub refusals: Option<Arc<Refusals>>,
}

impl Setup {
    /// The setup over the server at `api`, with the limits of [`quick`].
    #[must_use]
    pub fn on(api: &str) -> Self {
        Self {
            api: api.to_owned(),
            scripted: None,
            limits: quick(),
            fault: None,
            sink: None,
            reach: None,
            manifests: None,
            network: None,
            before: None,
            kinds: None,
            network_kind: NetworkKind::Unmetered,
            users: None,
            refusals: None,
        }
    }
}

/// Everything a test touches.
#[derive(Debug)]
pub struct Rig {
    /// The records and the state machine.
    pub downloads: Arc<Downloads>,
    /// The file transfer.
    pub engine: Arc<Engine>,
    /// The chapters the server lists.
    pub library: Arc<Library>,
    /// The cover pins.
    pub pins: Arc<Pins>,
    /// The session.
    pub session: Arc<Session>,
    /// The store.
    pub database: Arc<Database>,
    /// The download directory.
    pub directory: TempDir,
    /// The settings the rules are read from, on a temporary directory.
    pub settings: Arc<Settings>,
    /// The device the shell feeds the network through.
    pub device: Arc<Device>,
    /// The files that hold bytes.
    pub writing: Writing,
}

/// The session and the client of a start of the app on `api`.
///
/// # Panics
/// When a fixture cannot be set up, which fails the test.
#[must_use]
pub fn parts(api: &str) -> (Arc<Session>, Arc<Http>) {
    parts_of(api, None)
}

fn parts_of(api: &str, scripted: Option<Arc<dyn Scripted>>) -> (Arc<Session>, Arc<Http>) {
    let address = ServerAddress::new(api).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let http = match scripted {
        Some(server) => client_of(config, server),
        None => Http::build(config).expect("client"),
    };
    (session, Arc::new(http))
}

async fn after_a_while(
    answer: Result<WireResponse, TransportFailure>,
) -> Result<WireResponse, TransportFailure> {
    tokio::time::sleep(LATENCY).await;
    answer
}

fn client_of(config: Config, server: Arc<dyn Scripted>) -> Http {
    let start = Reachability::Reachable;
    Http::with_reachability(config, start, move |sent| -> ReplyFuture {
        Box::pin(after_a_while(server.answer(&sent)))
    })
}

fn settings_on_disk() -> Arc<Settings> {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("settings.json");
    let _kept = dir.keep();
    let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    settings
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("value");
    Arc::new(settings)
}

fn device_on(kind: NetworkKind) -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: kind,
        can_authenticate: CanAuthenticate::Nothing,
    };
    Arc::new(Device::with_port(
        Arc::new(FakeBiometricPrompt::default()),
        start,
    ))
}

fn content_over(
    database: &Arc<Database>,
    (session, http): (&Arc<Session>, &Arc<Http>),
    settings: &Arc<Settings>,
) -> Content {
    Content::build(ContentWiring {
        database: Arc::clone(database),
        session: Arc::clone(session),
        http: Arc::clone(http),
        settings: Arc::clone(settings),
    })
}

/// Every chapter is of the default type: untyped, so the rule of "other".
#[derive(Debug)]
struct Untyped;

impl Kinds for Untyped {
    fn book_type_of(&self, _: &ChapterId) -> gatuno_preferences::BookType {
        gatuno_preferences::BookType::Other
    }
}

fn sink_of(root: PathBuf, setup: &mut Setup, writing: Writing) -> Arc<dyn Sink> {
    let inner: Arc<dyn Sink> = match (setup.sink.take(), setup.fault) {
        (Some(sink), _) => sink,
        (None, Some(mode)) => Meddled::new(root, mode),
        (None, None) => Arc::new(DiskSink::new(root)),
    };
    Arc::new(Observed { inner, writing })
}

/// The parts a transfer is built over, before the test's own are put in their place.
struct Built {
    gear: Gear,
    session: Arc<Session>,
    settings: Arc<Settings>,
    device: Arc<Device>,
    writing: Writing,
}

/// The user of the test when it chose one, else the session of the app.
fn scopes_of(users: Option<&Arc<Users>>, session: &Arc<Session>) -> Arc<dyn Scopes> {
    match users {
        Some(chosen) => Arc::<Users>::clone(chosen),
        None => Arc::new(SessionScopes::new(Arc::clone(session))),
    }
}

fn gear_over(setup: &mut Setup, database: &Arc<Database>, root: &Path) -> Built {
    let (session, http) = parts_of(&setup.api, setup.scripted.take());
    let (settings, device) = (settings_on_disk(), device_on(setup.network_kind));
    let content = content_over(database, (&session, &http), &settings);
    let (kinds, reach) = (setup.kinds.take(), setup.reach.take());
    let (manifests, network) = (setup.manifests.take(), setup.network.take());
    let writing = Writing::default();
    let gear = Gear {
        manifests: manifests.unwrap_or_else(|| Arc::new(ContentManifests::new(Arc::new(content)))),
        network: network.unwrap_or_else(|| Arc::new(HttpNetwork::new(Arc::clone(&http)))),
        sink: sink_of(root.to_path_buf(), setup, writing.clone()),
        reach: reach.unwrap_or_else(|| Arc::new(HttpReach::new(http))),
        scopes: scopes_of(setup.users.as_ref(), &session),
        policy: Arc::new(DevicePolicy::new(
            Arc::clone(&settings),
            Arc::clone(&device),
        )),
        kinds: kinds.unwrap_or_else(|| Arc::new(Untyped)),
    };
    Built {
        gear,
        session,
        settings,
        device,
        writing,
    }
}

fn downloads_over(
    database: &Arc<Database>,
    library: &Arc<Library>,
    (root, scopes, refusals): (&Path, &Arc<dyn Scopes>, Option<Arc<Refusals>>),
) -> (Arc<Downloads>, Arc<Pins>) {
    let pins = Arc::new(Pins::default());
    let stored = Arc::new(StoredRecords::new(Arc::clone(database), Arc::clone(scopes)));
    let downloads = Downloads::new(Ports {
        records: Arc::new(Refusing {
            inner: stored,
            refusals: refusals.unwrap_or_default(),
        }),
        catalog: Arc::<Library>::clone(library),
        files: Arc::new(DiskFiles::new(root.to_path_buf())),
        covers: Arc::<Pins>::clone(&pins),
    });
    (Arc::new(downloads), pins)
}

fn nothing_before() -> Before {
    Before {
        database: store(),
        library: Library::new(2),
        directory: tempfile::tempdir().expect("directory"),
    }
}

/// Builds the transfer over `setup`.
///
/// # Panics
/// When a fixture cannot be set up, which fails the test.
#[must_use]
pub fn rig(mut setup: Setup) -> Rig {
    let Before {
        database,
        library,
        directory,
    } = setup.before.take().unwrap_or_else(nothing_before);
    let built = gear_over(&mut setup, &database, directory.path());
    let stores = (directory.path(), &built.gear.scopes, setup.refusals.take());
    let (downloads, pins) = downloads_over(&database, &library, stores);
    let engine = Engine::new(Arc::clone(&downloads), built.gear, setup.limits);
    Rig {
        downloads,
        engine: Arc::new(engine),
        library,
        pins,
        session: built.session,
        database,
        directory,
        settings: built.settings,
        device: built.device,
        writing: built.writing,
    }
}

impl Rig {
    /// Starts the engine on the runtime of the test.
    #[must_use]
    pub fn start(
        &self,
    ) -> tokio::task::JoinHandle<
        Result<gatuno_downloads::Cancelled, gatuno_downloads::AlreadyRunning>,
    > {
        tokio::spawn(run_engine(Arc::clone(&self.engine)))
    }

    /// Queues the chapters of the given numbers and lists them under `AKIRA`.
    ///
    /// # Panics
    /// When the request fails, which fails the test.
    pub async fn queue(&self, numbers: &[u32]) {
        let chapters: Vec<_> = numbers.iter().map(|number| chapter(*number)).collect();
        self.library.shelve(&book(AKIRA), &chapters);
        let selection = Selection::Chapters(chapters);
        let queued = self.downloads.apply(Request::Download, &selection).await;
        queued.expect("queue");
    }

    /// Runs the queue until nothing is left to run and says how that ended.
    ///
    /// # Errors
    /// [`gatuno_downloads::AlreadyRunning`] when a run is live.
    pub async fn drain(&self) -> Result<Drained, gatuno_downloads::AlreadyRunning> {
        self.engine.drain().await.map(|run| run.how)
    }

    /// The state of chapter `number`.
    ///
    /// # Panics
    /// When the store fails, which fails the test.
    #[must_use]
    pub fn state(&self, number: u32) -> Option<State> {
        self.downloads.state(&chapter(number)).expect("state")
    }

    /// Whether chapter `number` is in `state`.
    #[must_use]
    pub fn is(&self, number: u32, state: State) -> bool {
        self.state(number) == Some(state)
    }

    /// Whether chapter `number` is done or failed.
    #[must_use]
    pub fn ended(&self, number: u32) -> bool {
        matches!(self.state(number), Some(State::Done | State::Failed(_)))
    }

    /// Whether every chapter of `numbers` is done.
    #[must_use]
    pub fn all_done(&self, numbers: &[u32]) -> bool {
        numbers.iter().all(|number| self.is(*number, State::Done))
    }

    /// Where a file of chapter `number` lives, once it has its final name.
    #[must_use]
    pub fn file(&self, number: u32, name: &str) -> PathBuf {
        let ident = chapter(number);
        self.directory.path().join(ident.as_str()).join(name)
    }

    /// Whether the directory of chapter `number` exists.
    #[must_use]
    pub fn has_directory(&self, number: u32) -> bool {
        let ident = chapter(number);
        self.directory.path().join(ident.as_str()).exists()
    }

    /// The files in the directory of temporary files.
    #[must_use]
    pub fn temporaries(&self) -> Vec<PathBuf> {
        temporaries_in(self.directory.path())
    }

    /// Whether a file is being written: its temporary file is there and the transfer has put
    /// bytes in it, so it is past the opening of the file.
    #[must_use]
    pub fn is_writing(&self) -> bool {
        self.writing.any() && !self.temporaries().is_empty()
    }

    /// Whether no file is being written.
    #[must_use]
    pub fn is_quiet(&self) -> bool {
        self.temporaries().is_empty()
    }
}

async fn run_engine(
    engine: Arc<Engine>,
) -> Result<gatuno_downloads::Cancelled, gatuno_downloads::AlreadyRunning> {
    engine.run().await
}

/// The files in the directory of temporary files of `root`.
#[must_use]
pub fn temporaries_in(root: &Path) -> Vec<PathBuf> {
    let found = std::fs::read_dir(root.join(".partial"));
    found
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect()
}

/// Waits, up to fifteen seconds, until `ready` holds; fails the test when it never does.
///
/// # Panics
/// When the condition does not hold in time.
pub async fn until(what: &str, mut ready: impl FnMut() -> bool) {
    let mut waited = 0_u32;
    while !ready() && waited < 1500 {
        tokio::time::sleep(Duration::from_millis(10)).await;
        waited = waited.saturating_add(1);
    }
    assert!(ready(), "gave up waiting until {what}");
}

/// Runs `body` to the end on a fresh runtime.
pub fn on_runtime<T>(body: impl Future<Output = T>) -> T {
    super::run(body)
}

/// Runs `body` on a clock that jumps to the next timer when nothing else is left to do.
///
/// # Panics
/// When the runtime cannot be built, which fails the test.
pub fn on_paused_time<T>(body: impl Future<Output = T>) -> T {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    let runtime = builder.enable_all().start_paused(true).build();
    runtime.expect("runtime").block_on(body)
}

/// The manifest of an image chapter, as `GET /chapters/:id` sends it: the pages are given as
/// (url, size).
///
/// # Panics
/// When the recorded answer has no such field.
#[must_use]
pub fn images(number: u32, book: &BookId, pages: &[(String, Option<u64>)]) -> Value {
    let ident: ChapterId = chapter(number);
    let listed: Vec<_> = pages
        .iter()
        .enumerate()
        .map(|(index, (url, size))| {
            json!({"id": index, "index": index, "path": url,
                   "metadata": {"width": 800, "height": 1200, "sizeBytes": size}})
        })
        .collect();
    recorded_with("chapter-images", &json!({"id": ident.as_str(), "bookId": book.as_str(), "title": "c", "index": format!("{number}.00000"),
        "languageCode": "pt-BR", "contentType": "image", "scrapingStatus": "ready",
        "pages": listed})).expect("recorded")
}

/// Mounts the manifest of a chapter.
pub async fn mount(api: &HttpMock, number: u32, body: &Value) {
    let target = format!("/chapters/{}", chapter(number).as_str());
    let answer = ResponseTemplate::new(200).set_body_json(body);
    route(api, &target, answer).await;
}

/// Mounts any answer for the `GET` of a path.
pub async fn route(api: &HttpMock, target: &str, answer: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(target))
        .respond_with(answer)
        .mount(api.server())
        .await;
}
