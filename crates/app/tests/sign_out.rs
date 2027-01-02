//! The sign-out sequence over the real crates (#555): the real `gatuno-session` over the fake
//! secret store, the real `gatuno-http` over its scripted transport, `gatuno-realtime` over its
//! test constructor, and `gatuno-progress`, `gatuno-account` and `gatuno-content` over an
//! in-memory store. The bootstrap file is on a temporary directory.

#![cfg(test)]

use std::error::Error;
use std::future::{Future, pending};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use gatuno_account::{Account, Wiring as AccountWiring};
use gatuno_app::bootstrap::BootstrapFile;
use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_app::sign_out::{Backing, ClearSessionPending, Ports, SignOut, Signals, start};
use gatuno_content::{
    ChapterKind, Content, ContentError, Covers, ListQuery, Wiring as ContentWiring,
};
use gatuno_core::{BookId, ChapterId, DeviceId, ServerAddress, ServerOrigin, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_downloads::{Downloads, Engine, TransferWiring, Wiring as DownloadsWiring};
use gatuno_http::{
    Config as HttpConfig, Http, Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_images::{Directories, Images};
use gatuno_progress::{Cancelled, Progress, Save, Target, WriteError};
use gatuno_realtime::{Config as RealtimeConfig, Realtime};
use gatuno_session::{
    AuthState, Clock, Credentials, Owner, RefreshOutcome, RefreshPort, RefreshedTokens,
    SecretStore, Session, TestAuth, TestWiring, Token,
};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, api_allows, block_on, in_memory_store};
use http::{HeaderMap, HeaderValue, StatusCode};
use tempfile::TempDir;
use tokio::runtime::Handle;
use tokio::sync::Notify;
use tokio::time::{sleep, timeout};

type Outcome = Result<(), Box<dyn Error>>;

const SERVER: &str = "https://gatuno.example";
const DEVICE: &str = "123e4567-e89b-12d3-a456-426614174000";
const ANA: &str = "123e4567-e89b-12d3-a456-426614174000";
/// An access token that names ANA and expires far ahead.
const ANA_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
/// An access token that names another user.
const BRUNO_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const LIMIT: Duration = Duration::from_secs(10);

fn run<T>(scenario: impl Future<Output = Result<T, Box<dyn Error>>>) -> Result<T, Box<dyn Error>> {
    block_on(scenario)?
}

fn address() -> ServerAddress {
    ServerAddress::new(SERVER).expect("address")
}

fn credentials(access: &str, refresh: &str) -> Credentials {
    let origin = address().origin().clone();
    Credentials::new(origin, Token::new(access), Token::new(refresh))
}

fn device_start() -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::Nothing,
    }
}

fn config_in(dir: &TempDir, secrets: Arc<dyn SecretStore>) -> Config {
    let other = |name: &str| dir.path().join(name);
    Config {
        bootstrap_dir: BootstrapDir::new(dir.path()),
        settings_file: SettingsFile::new(other("settings.json")),
        store_dir: StoreDir::new(other("store")),
        cover_dir: CoverDir::new(other("covers")),
        page_cache_dir: PageCacheDir::new(other("pages")),
        download_dir: DownloadDir::new(other("downloads")),
        log_dir: LogDir::new(other("logs")),
        store_trash: TrashDir::new(other("store.trash")),
        cover_trash: TrashDir::new(other("covers.trash")),
        page_cache_trash: TrashDir::new(other("pages.trash")),
        download_trash: TrashDir::new(other("downloads.trash")),
        log_trash: TrashDir::new(other("logs.trash")),
        device_id_candidate: DeviceId::new(DEVICE).expect("device"),
        secret_store: secrets,
        biometric_prompt: Arc::new(FakeBiometricPrompt::new()),
        device_start: device_start(),
    }
}

fn wire(status: u16, body: &str) -> WireResponse {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    let (headers, body) = (HeaderMap::new(), Bytes::from(body.to_owned()));
    WireResponse {
        status,
        headers,
        body,
    }
}

const TAGS: &str = r#"{"data":[{"id":"5f1c1c52-0000-4000-8000-0000000000a1","name":"Action"}],"meta":null,"links":null}"#;
const PROFILE: &str = r#"{"data":{"id":"123e4567-e89b-12d3-a456-426614174000","userName":"ana","name":"Ana Lima","email":"ana@example.com","roles":[{"id":"5f1c1c52-0000-4000-8000-000000000002","name":"user","maxWeightSensitiveContent":0}],"permissions":[],"maxWeightSensitiveContent":0,"profileImageUrl":null,"profileBannerUrl":null,"createdAt":"2024-05-06T07:08:09.000Z","updatedAt":"2025-06-07T08:09:10.000Z"},"meta":null,"links":null}"#;
const NO_LIST: &str = r#"{"data":[],"meta":null,"links":null}"#;

/// How the scripted server behaves, changed by a scenario.
#[derive(Debug, Default)]
struct Net {
    offline: AtomicBool,
    /// What `/auth/logout` answers: 0 is a 200, 1 a 401 about the session, 2 a redirect off the
    /// server, 3 a 401 about the access token until it is renewed, 4 the same and
    /// `/auth/refresh` refuses to renew it.
    logout: AtomicUsize,
}

const BOOK_A: &str = "123e4567-e89b-12d3-a456-426614174001";
const BOOK_B: &str = "123e4567-e89b-12d3-a456-426614174002";

fn book_body(book: &str) -> String {
    format!(
        r#"{{"data":{{"id":"{book}","title":"T","description":null,"cover":null,"coverMetadata":null,"type":"manga","publication":2000,"totalChapters":1,"createdAt":"2024-05-06T07:08:09.000Z","updatedAt":"2025-06-07T08:09:10.000Z","authors":[],"tags":[],"sensitiveContent":[]}},"meta":null,"links":null}}"#
    )
}

fn redirect_off_server() -> WireResponse {
    let mut reply = wire(302, "");
    let target = HeaderValue::from_static("https://evil.example/steal");
    reply.headers.insert("location", target);
    reply
}

/// The refusals of the api v2.7.0: the one of `RefreshTokenGuard` and the one of `JwtAuthGuard`.
const SESSION_OVER: &str = r#"{"statusCode":401,"error":"Unauthorized","message":"Access Denied. No valid session found.","code":"REFRESH_SESSION_NOT_FOUND"}"#;
const ACCESS_EXPIRED: &str = r#"{"message":"Unauthorized","statusCode":401}"#;
const LOGGED_OUT: &str = r#"{"message":"Logged out successfully"}"#;
const RENEWED: &str =
    r#"{"accessToken":"renewed-access","refreshToken":"renewed-refresh","sessionId":"s"}"#;

fn logout_reply(net: &Net, request: &SentRequest) -> WireResponse {
    let renewed = text_of(request, "authorization") == "Bearer renewed-access";
    match net.logout.load(Ordering::SeqCst) {
        1 => wire(401, SESSION_OVER),
        2 => redirect_off_server(),
        3 | 4 if !renewed => wire(401, ACCESS_EXPIRED),
        _ => wire(200, LOGGED_OUT),
    }
}

fn refresh_reply(net: &Net) -> WireResponse {
    if net.logout.load(Ordering::SeqCst) == 4 {
        wire(401, SESSION_OVER)
    } else {
        wire(201, RENEWED)
    }
}

fn text_of<'sent>(request: &'sent SentRequest, name: &str) -> &'sent str {
    let value = request.headers.get(name);
    value
        .and_then(|value| value.to_str().ok())
        .unwrap_or("none")
}

fn answer(net: &Net, request: &SentRequest) -> Reply {
    if net.offline.load(Ordering::SeqCst) {
        return Err(TransportFailure::Offline);
    }
    if !api_allows(request.method.as_str(), request.url.path()) {
        return Ok(wire(404, ""));
    }
    match request.url.path() {
        "/health/liveness" => Ok(wire(200, "")),
        "/auth/logout" => Ok(logout_reply(net, request)),
        "/auth/refresh" => Ok(refresh_reply(net)),
        "/tags" => Ok(wire(200, TAGS)),
        "/authors" => Ok(wire(200, NO_LIST)),
        "/users/me" => Ok(wire(200, PROFILE)),
        path if path == format!("/books/{BOOK_A}") => Ok(wire(200, &book_body(BOOK_A))),
        path if path == format!("/books/{BOOK_B}") => Ok(wire(200, &book_body(BOOK_B))),
        _ => Ok(wire(404, "")),
    }
}

/// Everything a scenario touches.
struct World {
    dir: TempDir,
    secrets: Arc<FakeSecretStore>,
    config: Config,
    file: BootstrapFile,
    session: Arc<Session>,
    http: Arc<Http>,
    database: Arc<Database>,
    content: Arc<Content>,
    progress: Arc<Progress>,
    net: Arc<Net>,
    covers: Arc<Covers>,
    engine: Arc<Engine>,
    sign_out: SignOut,
}

/// What the world is built over besides the session.
struct Wiring {
    http: Arc<Http>,
    database: Arc<Database>,
    content: Arc<Content>,
    progress: Arc<Progress>,
    covers: Arc<Covers>,
    engine: Arc<Engine>,
    ports: Ports,
}

fn ready(reply: Reply) -> ReplyFuture {
    Box::pin(std::future::ready(reply))
}

fn client(session: &Arc<Session>, net: &Arc<Net>, server: ServerAddress) -> Arc<Http> {
    let config = HttpConfig::new(Arc::clone(session), Some(server), DEVICE);
    let reply = Arc::clone(net);
    let http = Http::with_transport(config, move |request| ready(answer(&reply, &request)));
    Arc::new(http)
}

/// The domains over the store, the session and the client.
fn domains(
    session: &Arc<Session>,
    config: &Config,
    (http, database): (&Arc<Http>, &Arc<Database>),
) -> (Arc<Account>, Arc<Content>, Arc<Progress>) {
    let account = AccountWiring {
        database: Arc::clone(database),
        session: Arc::clone(session),
        http: Arc::clone(http),
    };
    let account = Arc::new(Account::build(account, &Handle::current()));
    let settings = gatuno_preferences::open(
        config.settings_file.as_path().to_path_buf(),
        Arc::clone(&config.secret_store),
    );
    let content = Content::build(ContentWiring {
        settings: Arc::new(settings),
        database: Arc::clone(database),
        session: Arc::clone(session),
        http: Arc::clone(http),
    });
    let progress = Progress::build(Arc::clone(database), Arc::clone(session));
    (account, Arc::new(content), Arc::new(progress))
}

/// The downloads object over the same store, session and client.
fn downloads_of(
    session: &Arc<Session>,
    directory: &std::path::Path,
    (content, http, database): (&Arc<Content>, &Arc<Http>, &Arc<Database>),
) -> Arc<Downloads> {
    let directories = Directories {
        covers: directory.join("covers"),
        pages: directory.join("pages"),
    };
    let images = Images::build(directories, Arc::clone(database), Arc::clone(http));
    let covers = gatuno_content::StoredCovers::new(Arc::clone(database), Arc::new(images));
    Arc::new(Downloads::build(DownloadsWiring {
        database: Arc::clone(database),
        content: Arc::clone(content),
        covers: Arc::new(covers),
        directory: directory.to_path_buf(),
        session: Arc::clone(session),
    }))
}

/// The download engine over the same store, session and client.
fn engine_of(
    session: &Arc<Session>,
    config: &Config,
    parts: (&Arc<Content>, &Arc<Http>, &Arc<Database>),
) -> Arc<Engine> {
    let directory = config.download_dir.as_path().to_path_buf();
    let downloads = downloads_of(session, &directory, parts);
    let wiring = TransferWiring {
        content: Arc::clone(parts.0),
        http: Arc::clone(parts.1),
        session: Arc::clone(session),
        directory,
        settings: settings_of(config),
        device: Arc::new(Device::with_port(
            Arc::new(FakeBiometricPrompt::new()),
            device_start(),
        )),
    };
    Arc::new(Engine::build(downloads, wiring))
}

fn settings_of(config: &Config) -> Arc<gatuno_preferences::Settings> {
    let file = config.settings_file.as_path().to_path_buf();
    Arc::new(gatuno_preferences::open(
        file,
        Arc::clone(&config.secret_store),
    ))
}

/// The covers over the store and a cover directory of the world.
fn covers_of(dir: &TempDir, database: &Arc<Database>, http: &Arc<Http>) -> Arc<Covers> {
    let directories = Directories {
        covers: dir.path().join("covers"),
        pages: dir.path().join("pages"),
    };
    let images = Images::build(directories, Arc::clone(database), Arc::clone(http));
    Arc::new(Covers::build(Arc::clone(database), Arc::new(images)))
}

/// The ports over everything the world built.
fn ports_over(
    session: &Arc<Session>,
    config: &Config,
    (file, built): (BootstrapFile, &Built),
) -> Ports {
    let realtime = RealtimeConfig::new(Arc::clone(session), Some(address()), DEVICE);
    let realtime = Realtime::with_connector(realtime, |_| Box::pin(pending()));
    Ports::over(Backing {
        session: Arc::clone(session),
        secrets: Arc::clone(&config.secret_store),
        file,
        http: Arc::clone(&built.http),
        realtime: Arc::new(realtime),
        account: Arc::clone(&built.account),
        content: Arc::clone(&built.content),
        covers: Arc::clone(&built.covers),
        bootstrap_dir: config.bootstrap_dir.clone(),
        progress: Arc::clone(&built.progress),
        engine: Some(Arc::clone(&built.engine)),
    })
}

/// The objects over the store.
struct Built {
    http: Arc<Http>,
    database: Arc<Database>,
    account: Arc<Account>,
    content: Arc<Content>,
    progress: Arc<Progress>,
    covers: Arc<Covers>,
    engine: Arc<Engine>,
}

fn built(
    session: &Arc<Session>,
    (dir, config): (&TempDir, &Config),
    http: Arc<Http>,
) -> Result<Built, Box<dyn Error>> {
    let sets = [
        Images::set(),
        Account::set(),
        Content::set(),
        Progress::set(),
        Downloads::set(),
    ];
    let database = Arc::new(in_memory_store(&sets)?);
    let (account, content, progress) = domains(session, config, (&http, &database));
    let covers = covers_of(dir, &database, &http);
    let engine = engine_of(session, config, (&content, &http, &database));
    Ok(Built {
        http,
        database,
        account,
        content,
        progress,
        covers,
        engine,
    })
}

fn wiring(
    session: &Arc<Session>,
    (dir, config): (&TempDir, &Config),
    (http, file): (Arc<Http>, BootstrapFile),
) -> Result<Wiring, Box<dyn Error>> {
    let built = built(session, (dir, config), http)?;
    let ports = ports_over(session, config, (file, &built));
    Ok(Wiring {
        http: built.http,
        database: built.database,
        content: built.content,
        progress: built.progress,
        covers: built.covers,
        engine: built.engine,
        ports,
    })
}

fn signals_of(session: &Session) -> Signals {
    Signals {
        auth: session.auth_state(),
        saved_sign_ins: session.saved_sign_ins(),
        session_ended: session.session_ended(),
    }
}

impl World {
    /// A session signed in as ANA over a fresh fake secret store.
    fn new() -> Result<Self, Box<dyn Error>> {
        let secrets = Arc::new(FakeSecretStore::new());
        let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(&secrets);
        let origin = address().origin().clone();
        let session = Session::with_auth_state(store, origin, &TestAuth::SignedOut)?;
        session.store_sign_in(credentials(ANA_TOKEN, "refresh-ana"))?;
        Self::over(secrets, Arc::new(session))
    }

    fn over(secrets: Arc<FakeSecretStore>, session: Arc<Session>) -> Result<Self, Box<dyn Error>> {
        Self::at(secrets, session, address())
    }

    /// The client talks to `server`, which may not be the one that issued the tokens.
    fn at(
        secrets: Arc<FakeSecretStore>,
        session: Arc<Session>,
        server: ServerAddress,
    ) -> Result<Self, Box<dyn Error>> {
        let dir = tempfile::tempdir()?;
        let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(&secrets);
        let config = config_in(&dir, store);
        let net = Arc::new(Net::default());
        let http = client(&session, &net, server);
        let file = BootstrapFile::new(&config);
        let built = wiring(&session, (&dir, &config), (http, file.clone()))?;
        let signals = signals_of(&session);
        Ok(Self {
            dir,
            secrets,
            config,
            file,
            sign_out: SignOut::build(built.ports, signals, &Handle::current()),
            session,
            http: built.http,
            database: built.database,
            content: built.content,
            progress: built.progress,
            covers: built.covers,
            engine: built.engine,
            net,
        })
    }

    fn requests(&self, path: &str) -> Vec<SentRequest> {
        let mut seen = self.http.recorded();
        seen.retain(|request| request.url.path() == path);
        seen
    }

    fn field(&self) -> Result<ClearSessionPending, Box<dyn Error>> {
        Ok(self.file.read().map_err(|_| "unreadable")?.clear_session)
    }

    fn entries(&self) -> usize {
        self.secrets.entry_count(Owner::Session)
    }

    /// Makes the next `calls` calls of the session owner fail, as a store that cannot delete.
    fn break_store(&self, calls: usize) {
        self.secrets
            .fail_next_calls_transient(Owner::Session, calls);
    }

    fn rows(&self, table: &str) -> Result<i64, Box<dyn Error>> {
        let connection = self.database.connection();
        let sql = format!("SELECT COUNT(*) FROM {table}");
        Ok(connection.query_row(&sql, [], |row| row.get(0))?)
    }

    /// A session over the same secret store, as a cold start builds it.
    fn cold_start(&self) -> Result<Session, Box<dyn Error>> {
        let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(&self.secrets);
        let origin = address().origin().clone();
        Ok(Session::with_auth_state(
            store,
            origin,
            &TestAuth::SignedOut,
        )?)
    }
}

/// Waits until `check` holds, a guard against a task that never runs.
async fn until(check: impl FnMut() -> bool) -> Outcome {
    timeout(LIMIT, polling(check)).await?;
    Ok(())
}

async fn polling(mut check: impl FnMut() -> bool) {
    while !check() {
        sleep(Duration::from_millis(5)).await;
    }
}

fn auth_of(session: &Session) -> &'static str {
    match session.auth_state().current() {
        AuthState::SignedOut => "signed out",
        AuthState::SignedIn(_) => "signed in",
    }
}

/// What a scenario saw, one line each, for one `assert_eq!` of the whole list.
type Facts = Vec<String>;

fn facts<const N: usize>(lines: [String; N]) -> Facts {
    lines.into()
}

fn bearer_of(world: &World) -> String {
    let sent = world.requests("/auth/logout");
    let header = sent
        .first()
        .and_then(|each| each.headers.get("authorization"));
    header
        .and_then(|value| value.to_str().ok())
        .unwrap_or("none")
        .to_owned()
}

// ---- scenarios ----

async fn plain_sign_out() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    let result = world.sign_out.run().await;
    Ok(facts([
        format!("result {result:?}"),
        format!("auth {}", auth_of(&world.session)),
        format!("entries {}", world.entries()),
        format!("logouts {}", world.requests("/auth/logout").len()),
        format!("bearer {}", bearer_of(&world)),
        format!("field {:?}", world.field()?),
    ]))
}

#[test]
fn a_sign_out_clears_the_session_and_calls_logout_with_the_detached_token() {
    let seen = run(plain_sign_out()).expect("scenario");
    assert_eq!(
        seen,
        [
            "result Cleared".to_owned(),
            "auth signed out".to_owned(),
            "entries 0".to_owned(),
            "logouts 1".to_owned(),
            format!("bearer Bearer {ANA_TOKEN}"),
            "field None".to_owned(),
        ]
    );
}

async fn offline_sign_out() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.net.offline.store(true, Ordering::SeqCst);
    let result = world.sign_out.run().await;
    Ok(facts([
        format!("result {result:?}"),
        format!("auth {}", auth_of(&world.session)),
        format!("entries {}", world.entries()),
    ]))
}

#[test]
fn sign_out_completes_offline_and_a_failed_logout_changes_nothing_locally() {
    let seen = run(offline_sign_out()).expect("scenario");
    assert_eq!(seen, ["result Cleared", "auth signed out", "entries 0"]);
}

async fn failed_clear_then_start() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.break_store(2);
    let result = world.sign_out.run().await;
    let marked = (world.field()?, world.entries() > 0);
    let logouts = world.requests("/auth/logout").len();
    let started = start(ClearSessionPending::Pending, &world.config);
    Ok(facts([
        format!("result {result:?}"),
        format!("auth {}", auth_of(&world.session)),
        format!("field and leftovers {marked:?}"),
        format!("logouts {logouts}"),
        format!("start {started:?}"),
        format!("entries {}", world.entries()),
        format!("field {:?}", world.field()?),
        format!("cold {}", auth_of(&world.cold_start()?)),
    ]))
}

#[test]
fn a_failed_clear_marks_the_field_and_the_next_start_clears_and_resets_it() {
    let seen = run(failed_clear_then_start()).expect("scenario");
    assert_eq!(
        seen,
        [
            "result MarkedPending",
            "auth signed out",
            "field and leftovers (Pending, true)",
            "logouts 1",
            "start Ok(())",
            "entries 0",
            "field None",
            "cold signed out",
        ]
    );
}

async fn failing_start() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.break_store(2);
    world.sign_out.run().await;
    world.break_store(1);
    let refused = start(ClearSessionPending::Pending, &world.config);
    let kept = (world.field()?, world.entries() > 0);
    let again = start(ClearSessionPending::Pending, &world.config);
    Ok(facts([
        format!("refused {refused:?}"),
        format!("kept {kept:?}"),
        format!("again {again:?}"),
        format!("entries {}", world.entries()),
    ]))
}

#[test]
fn a_start_whose_clear_fails_keeps_the_field_and_fails() {
    let seen = run(failing_start()).expect("scenario");
    assert_eq!(
        seen,
        [
            "refused Err(SecretStoreUnavailable)",
            "kept (Pending, true)",
            "again Ok(())",
            "entries 0",
        ]
    );
}

fn start_with_none() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    let started = start(ClearSessionPending::None, &world.config);
    Ok(facts([
        format!("start {started:?}"),
        format!("kept {}", world.entries() > 0),
        format!("cold {}", auth_of(&world.cold_start()?)),
    ]))
}

#[test]
fn a_start_with_the_field_at_none_clears_nothing() {
    let runtime = gatuno_testkit::runtime().expect("runtime");
    let _entered = runtime.enter();
    let seen = start_with_none().expect("scenario");
    assert_eq!(seen, ["start Ok(())", "kept true", "cold signed in"]);
}

async fn unwritable_field() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    std::fs::write(world.dir.path().join("bootstrap.json"), b"not json")?;
    world.break_store(2);
    let result = world.sign_out.run().await;
    Ok(facts([
        format!("result {result:?}"),
        format!("auth {}", auth_of(&world.session)),
        format!("logouts {}", world.requests("/auth/logout").len()),
    ]))
}

#[test]
fn a_field_that_cannot_be_written_is_may_remain_and_the_teardown_still_runs() {
    let seen = run(unwritable_field()).expect("scenario");
    assert_eq!(seen, ["result MayRemain", "auth signed out", "logouts 1"]);
}

async fn run_on_signed_out() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.break_store(2);
    let first = world.sign_out.run().await;
    let left = world.entries() > 0;
    let second = world.sign_out.run().await;
    Ok(facts([
        format!("first {first:?}"),
        format!("left {left}"),
        format!("second {second:?}"),
        format!("entries {}", world.entries()),
        format!("logouts {}", world.requests("/auth/logout").len()),
        format!("field {:?}", world.field()?),
    ]))
}

#[test]
fn a_run_on_a_signed_out_session_clears_what_a_failed_run_left_and_sends_no_logout() {
    let seen = run(run_on_signed_out()).expect("scenario");
    assert_eq!(
        seen,
        [
            "first MarkedPending",
            "left true",
            "second Cleared",
            "entries 0",
            "logouts 1",
            "field None",
        ]
    );
}

async fn sign_in_after_failed_clear() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.break_store(2);
    let result = world.sign_out.run().await;
    let session = &world.session;
    session.store_sign_in(credentials(BRUNO_TOKEN, "refresh-bruno"))?;
    until(|| {
        world
            .field()
            .is_ok_and(|field| field == ClearSessionPending::None)
    })
    .await?;
    let started = start(world.field()?, &world.config);
    Ok(facts([
        format!("result {result:?}"),
        format!("start {started:?}"),
        format!("cold {}", auth_of(&world.cold_start()?)),
    ]))
}

#[test]
fn a_saved_sign_in_resets_the_field_and_the_next_cold_start_keeps_the_user() {
    let seen = run(sign_in_after_failed_clear()).expect("scenario");
    assert_eq!(
        seen,
        ["result MarkedPending", "start Ok(())", "cold signed in"]
    );
}

async fn two_runs() -> Result<Facts, Box<dyn Error>> {
    let world = Arc::new(World::new()?);
    let other = Arc::clone(&world);
    let second = tokio::spawn(async move { other.sign_out.run().await });
    let first = world.sign_out.run().await;
    Ok(facts([
        format!("results {:?}", (first, second.await?)),
        format!("logouts {}", world.requests("/auth/logout").len()),
    ]))
}

#[test]
fn two_runs_at_once_send_one_logout_and_both_return_a_result() {
    let seen = run(two_runs()).expect("scenario");
    assert_eq!(seen, ["results (Cleared, Cleared)", "logouts 1"]);
}

fn late_save() -> Result<Save, Box<dyn Error>> {
    Ok(Save {
        target: Target {
            book: BookId::new("123e4567-e89b-12d3-a456-426614174001")?,
            chapter: ChapterId::new("123e4567-e89b-12d3-a456-426614174201")?,
            kind: ChapterKind::Image,
            total_pages: Some(10),
        },
        page: 1,
        furthest: 1,
    })
}

async fn work_in_flight() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    let operation = world.progress.begin();
    let scope = world.progress.scope();
    world.sign_out.run().await;
    let save = late_save()?;
    let cancelled = operation.run(pending::<()>()).await;
    let written = operation.save(&save).err();
    // Whatever escapes the cancel writes nothing: the scope is older than the session's.
    let late = world.progress.save(&scope, &save).err();
    Ok(facts([
        format!("run {cancelled:?}"),
        format!("save {written:?}"),
        format!("late {late:?}"),
        format!("rows {}", world.rows("progress_entries")?),
    ]))
}

#[test]
fn work_in_flight_is_cancelled_and_a_late_write_is_dropped() {
    let seen = run(work_in_flight()).expect("scenario");
    assert_eq!(
        seen,
        [
            format!("run {:?}", Err::<(), _>(Cancelled)),
            format!("save {:?}", Some(WriteError::Cancelled)),
            format!("late {:?}", Some(WriteError::Stale)),
            "rows 0".to_owned(),
        ]
    );
}

async fn download_run_in_flight() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    let engine = Arc::clone(&world.engine);
    let running = tokio::spawn(async move { engine.run().await });
    // Let the run register its scope before the sign-out captures it, and its reconcile, which
    // sweeps the directory, go by before the file of a finished chapter is put there.
    sleep(Duration::from_millis(100)).await;
    let chapter = world.config.download_dir.as_path().join(ANA);
    std::fs::create_dir_all(&chapter)?;
    let file = chapter.join("1.png");
    std::fs::write(&file, b"finished")?;
    world.sign_out.run().await;
    let ended = timeout(LIMIT, running).await??;
    Ok(facts([
        format!("run {ended:?}"),
        format!("file {}", file.exists()),
    ]))
}

/// What this shows is the outcome: the run is gone after the sign-out and the files of a
/// finished chapter are not touched by it. It cannot tell the engine cancel of the ports from the
/// engine waking on the change of the authentication state (`Scopes::watch`), since both end the
/// run; the first is exercised by `Engine::cancel` in the downloads crate.
#[test]
fn a_download_run_does_not_outlive_the_sign_out_and_its_files_stay() {
    let seen = run(download_run_in_flight()).expect("scenario");
    assert_eq!(seen, ["run Ok(Cancelled)", "file true"]);
}

async fn cached_data() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.content.tags().await?;
    world.content.authors().await?;
    until(|| world.rows("account_profile").is_ok_and(|rows| rows == 1)).await?;
    let before = (
        world.rows("account_profile")?,
        world.rows("content_tag_list")?,
    );
    world.sign_out.run().await;
    let after = (
        world.rows("account_profile")?,
        world.rows("content_tag_list")?,
        world.rows("content_author_list")?,
        world.rows("content_list_loads")?,
    );
    // A guest who is offline is not served the lists of the user who signed out.
    world.net.offline.store(true, Ordering::SeqCst);
    let offline = world.content.tags().await.err();
    Ok(facts([
        format!("before {before:?}"),
        format!("after {after:?}"),
        format!("offline {offline:?}"),
    ]))
}

#[test]
fn the_cached_profile_and_the_cached_lists_are_removed() {
    let seen = run(cached_data()).expect("scenario");
    assert_eq!(
        seen,
        [
            "before (1, 1)".to_owned(),
            "after (0, 0, 0, 0)".to_owned(),
            format!("offline {:?}", Some(ContentError::Offline)),
        ]
    );
}

async fn another_user() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.content.tags().await?;
    let before = world.rows("content_tag_list")?;
    let session = &world.session;
    session.store_sign_in(credentials(BRUNO_TOKEN, "refresh-bruno"))?;
    until(|| world.rows("content_tag_list").is_ok_and(|rows| rows == 0)).await?;
    Ok(facts([
        format!("before {before}"),
        format!("loads {}", world.rows("content_list_loads")?),
    ]))
}

#[test]
fn another_user_signing_in_removes_the_cached_lists_of_the_first() {
    let seen = run(another_user()).expect("scenario");
    assert_eq!(seen, ["before 1", "loads 0"]);
}

/// A refresh port that waits to be released, then answers once.
#[derive(Debug)]
struct HeldPort {
    answer: Mutex<Option<RefreshOutcome>>,
    entered: Notify,
    release: Notify,
}

impl HeldPort {
    fn new(answer: RefreshOutcome) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(Some(answer)),
            entered: Notify::new(),
            release: Notify::new(),
        })
    }
}

#[async_trait::async_trait]
impl RefreshPort for HeldPort {
    async fn refresh(&self, _origin: &ServerOrigin, _refresh_token: &Token) -> RefreshOutcome {
        self.entered.notify_one();
        self.release.notified().await;
        let mut answer = self.answer.lock().unwrap_or_else(PoisonError::into_inner);
        answer.take().unwrap_or(RefreshOutcome::Transient)
    }
}

#[derive(Debug)]
struct StoppedClock;

impl Clock for StoppedClock {
    fn now_secs(&self) -> u64 {
        0
    }
}

fn world_with_port(port: &Arc<HeldPort>) -> Result<World, Box<dyn Error>> {
    let secrets = Arc::new(FakeSecretStore::new());
    let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(&secrets);
    let origin = address().origin().clone();
    let refresh: Arc<dyn RefreshPort> = Arc::<HeldPort>::clone(port);
    let wiring = TestWiring::new(origin, refresh, Arc::new(StoppedClock));
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(ANA)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let session = Session::with_refresh(store, &auth, wiring.scheduled_on(&Handle::current()))?;
    World::over(secrets, Arc::new(session))
}

async fn refused_refresh() -> Result<Facts, Box<dyn Error>> {
    let port = HeldPort::new(RefreshOutcome::Refused);
    let world = world_with_port(&port)?;
    let session = Arc::clone(&world.session);
    let refreshing = tokio::spawn(async move { session.refresh().await });
    port.entered.notified().await;
    port.release.notify_one();
    refreshing.await?.ok();
    until(|| world.requests("/auth/logout").len() == 1).await?;
    Ok(facts([
        format!("auth {}", auth_of(&world.session)),
        format!("entries {}", world.entries()),
    ]))
}

#[test]
fn a_refused_refresh_runs_the_same_sequence() {
    let seen = run(refused_refresh()).expect("scenario");
    assert_eq!(seen, ["auth signed out", "entries 0"]);
}

async fn refresh_after_sign_out() -> Result<Facts, Box<dyn Error>> {
    let renewed = RefreshedTokens {
        access: Token::new(BRUNO_TOKEN),
        refresh: Token::new("rotated"),
    };
    let port = HeldPort::new(RefreshOutcome::Renewed(renewed));
    let world = world_with_port(&port)?;
    let session = Arc::clone(&world.session);
    let refreshing = tokio::spawn(async move { session.refresh().await });
    port.entered.notified().await;
    let result = world.sign_out.run().await;
    port.release.notify_one();
    refreshing.await?.ok();
    Ok(facts([
        format!("result {result:?}"),
        format!("auth {}", auth_of(&world.session)),
        format!("entries {}", world.entries()),
        format!("cold {}", auth_of(&world.cold_start()?)),
    ]))
}

#[test]
fn a_refresh_that_answers_after_the_sign_out_is_dropped() {
    let seen = run(refresh_after_sign_out()).expect("scenario");
    assert_eq!(
        seen,
        [
            "result Cleared",
            "auth signed out",
            "entries 0",
            "cold signed out"
        ]
    );
}

// ---- cached books ----

/// How the user of the cached books goes away.
#[derive(Debug, Clone, Copy)]
enum Leaves {
    SignsOut,
    AnotherSignsIn,
}

fn insert_chapter(world: &World, book: &str, chapter: &str) -> Outcome {
    let connection = world.database.connection();
    let added = connection.execute(
        "INSERT INTO content_chapters (owner, id, book_id, chapter_index, language_code, \
         content_type, cached_at, last_accessed_at) VALUES (?1, ?2, ?3, 1, 'en', 'image', 0, 0)",
        (ANA, chapter, book),
    );
    drop(connection);
    added?;
    Ok(())
}

/// Which of the two books the cache gives the user of the session.
fn cached_ids(content: &Content) -> Result<Vec<&'static str>, Box<dyn Error>> {
    let mut found = Vec::new();
    for (book, name) in [(BOOK_A, "downloaded"), (BOOK_B, "other")] {
        let read = content.book(&BookId::new(book)?)?;
        found.extend(read.map(|_| name));
    }
    Ok(found)
}

async fn seed_books(world: &World) -> Outcome {
    for (book, chapter) in [(BOOK_A, "c1"), (BOOK_B, "c2")] {
        world.content.book_details(&BookId::new(book)?).await?;
        insert_chapter(world, book, chapter)?;
    }
    let owner = format!("download:{ANA}");
    world.covers.pin(&BookId::new(BOOK_A)?, &owner)?;
    Ok(())
}

async fn leave(world: &World, leaves: Leaves) -> Outcome {
    match leaves {
        Leaves::SignsOut => drop(world.sign_out.run().await),
        Leaves::AnotherSignsIn => {
            let bruno = credentials(BRUNO_TOKEN, "refresh-bruno");
            world.session.store_sign_in(bruno)?;
            until(|| world.rows("content_books").is_ok_and(|rows| rows == 1)).await?;
        }
    }
    Ok(())
}

async fn cached_books(leaves: Leaves) -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    seed_books(&world).await?;
    let before = (
        world.rows("content_books")?,
        world.rows("content_chapters")?,
    );
    leave(&world, leaves).await?;
    let after = (
        world.rows("content_books")?,
        world.rows("content_chapters")?,
    );
    // The downloaded book is of the user who left: nobody else reads it, and it is there again
    // when they are back.
    let shown = cached_ids(&world.content)?;
    world
        .session
        .store_sign_in(credentials(ANA_TOKEN, "refresh-ana"))?;
    Ok(facts([
        format!("before {before:?}"),
        format!("after {after:?}"),
        format!("shown to the next {shown:?}"),
        format!("shown to the user back {:?}", cached_ids(&world.content)?),
    ]))
}

#[test]
fn sign_out_removes_the_cached_books_no_download_pins_and_keeps_the_downloaded_one() {
    let seen = run(cached_books(Leaves::SignsOut)).expect("scenario");
    assert_eq!(
        seen,
        [
            "before (2, 2)",
            "after (1, 1)",
            "shown to the next []",
            "shown to the user back [\"downloaded\"]"
        ]
    );
}

#[test]
fn another_user_signing_in_removes_the_cached_books_no_download_pins() {
    let seen = run(cached_books(Leaves::AnotherSignsIn)).expect("scenario");
    assert_eq!(
        seen,
        [
            "before (2, 2)",
            "after (1, 1)",
            "shown to the next []",
            "shown to the user back [\"downloaded\"]"
        ]
    );
}

// ---- wipes that fail ----

/// Makes the delete of the load records fail, or work again.
fn guard_loads(world: &World, sql: &str) -> Outcome {
    let connection = world.database.connection();
    let done = connection.execute_batch(sql);
    drop(connection);
    Ok(done?)
}

async fn failing_wipe() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.content.tags().await?;
    let marker = world.dir.path().join("wipe_pending");
    guard_loads(
        &world,
        "CREATE TRIGGER keep BEFORE DELETE ON content_list_loads \
         BEGIN SELECT RAISE(ABORT, 'no'); END;",
    )?;
    let result = world.sign_out.run().await;
    let held = (marker.exists(), world.rows("content_list_loads")?);
    guard_loads(&world, "DROP TRIGGER keep;")?;
    world.sign_out.finish_wipes().await;
    let after = (marker.exists(), world.rows("content_list_loads")?);
    Ok(facts([
        format!("result {result:?}"),
        format!("marker and rows {held:?}"),
        format!("after the start {after:?}"),
    ]))
}

#[test]
fn a_wipe_that_fails_sets_the_marker_and_the_next_start_runs_it() {
    let seen = run(failing_wipe()).expect("scenario");
    assert_eq!(
        seen,
        [
            "result Cleared",
            "marker and rows (true, 1)",
            "after the start (false, 0)",
        ]
    );
}

/// What an offline book list answers: how many books, or the typed error.
async fn listed(content: &Content) -> String {
    let answer = content.books(&ListQuery::default()).await;
    answer.map_or_else(
        |error| format!("{error:?}"),
        |loaded| format!("{} books", loaded.value.books.len()),
    )
}

/// An open list: it loads again as soon as the auth state changes, as `home` and `browse` do.
fn open_list(world: &World) -> tokio::task::JoinHandle<String> {
    let (content, mut auth) = (Arc::clone(&world.content), world.session.auth_state());
    tokio::spawn(async move {
        auth.changed().await;
        listed(&content).await
    })
}

/// The content object the next start builds over the same store and secret store.
fn next_start(world: &World) -> Result<Arc<Content>, Box<dyn Error>> {
    let session = Arc::new(world.cold_start()?);
    let http = client(&session, &world.net, address());
    let (_account, content, _progress) = domains(&session, &world.config, (&http, &world.database));
    Ok(content)
}

/// Whether a wipe is owed, and how many books are stored.
fn owed(world: &World) -> Result<(bool, i64), Box<dyn Error>> {
    let marker = world.dir.path().join("wipe_pending");
    Ok((marker.exists(), world.rows("content_books")?))
}

/// The user's books cached, the server out of reach, and a store that deletes no book.
async fn stuck_books() -> Result<World, Box<dyn Error>> {
    let world = World::new()?;
    seed_books(&world).await?;
    world.net.offline.store(true, Ordering::SeqCst);
    let keep = "CREATE TRIGGER keep BEFORE DELETE ON content_books \
                BEGIN SELECT RAISE(ABORT, 'no'); END;";
    guard_loads(&world, keep)?;
    Ok(world)
}

async fn failing_books_wipe() -> Result<Facts, Box<dyn Error>> {
    let world = stuck_books().await?;
    let before = listed(&world.content).await;
    let reload = open_list(&world);
    world.sign_out.run().await;
    let reloaded = reload.await?;
    let held = owed(&world)?;
    let next = next_start(&world)?;
    let after_start = (listed(&next).await, cached_ids(&next)?);
    guard_loads(&world, "DROP TRIGGER keep;")?;
    world.sign_out.finish_wipes().await;
    let wiped = owed(&world)?;
    Ok(facts([
        format!("the user offline {before}"),
        format!("the open list {reloaded}"),
        format!("marker and rows {held:?}"),
        format!("the next start {after_start:?}"),
        format!("after the owed wipe {wiped:?}"),
        format!("the list then {}", listed(&world.content).await),
    ]))
}

#[test]
fn a_guest_sees_no_book_of_the_last_user_while_the_wipe_is_owed_nor_after_it() {
    let seen = run(failing_books_wipe()).expect("scenario");
    assert_eq!(
        seen,
        [
            "the user offline 2 books",
            "the open list Offline",
            "marker and rows (true, 2)",
            "the next start (\"Offline\", [])",
            "after the owed wipe (false, 1)",
            "the list then Offline",
        ]
    );
}

// ---- the logout request ----

/// The logout requests, each as what the api reads of it.
fn logouts_of(world: &World) -> Facts {
    let sent = world.requests("/auth/logout");
    sent.iter()
        .map(|each| {
            let text = |name| text_of(each, name);
            let (bearer, cookie) = (text("authorization"), text("cookie"));
            format!("{} {bearer}, {cookie}", each.method)
        })
        .collect()
}

async fn logout_request() -> Result<(Facts, Facts), Box<dyn Error>> {
    let world = World::new()?;
    world.sign_out.run().await;
    let sent = world.requests("/auth/logout");
    let first = sent.first().ok_or("no logout")?;
    let rest = ["x-client-platform", "x-device-id"].map(|name| text_of(first, name).to_owned());
    Ok((logouts_of(&world), rest.into()))
}

#[test]
fn the_logout_request_has_the_method_the_headers_and_the_cookie_the_api_reads() {
    let (sent, rest) = run(logout_request()).expect("scenario");
    let expected = format!("GET Bearer {ANA_TOKEN}, refreshToken=refresh-ana");
    assert_eq!(sent, [expected]);
    // Without the platform the api takes the app for a browser and asks for a CSRF token.
    assert_eq!(rest, ["mobile", DEVICE]);
}

async fn redirected_logout() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.net.logout.store(2, Ordering::SeqCst);
    world.sign_out.run().await;
    let all = world.http.recorded();
    let off: Vec<&SentRequest> = all
        .iter()
        .filter(|sent| sent.url.host_str() == Some("evil.example"))
        .collect();
    let leaked = off
        .iter()
        .filter(|sent| {
            sent.headers.contains_key("authorization") || sent.headers.contains_key("cookie")
        })
        .count();
    Ok(facts([
        format!("followed {}", off.len()),
        format!("with credentials {leaked}"),
    ]))
}

#[test]
fn a_logout_redirected_off_the_server_loses_the_authorization_and_the_cookie() {
    let seen = run(redirected_logout()).expect("scenario");
    assert_eq!(seen, ["followed 1", "with credentials 0"]);
}

async fn foreign_credentials() -> Result<Facts, Box<dyn Error>> {
    let secrets = Arc::new(FakeSecretStore::new());
    let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(&secrets);
    let session =
        Session::with_auth_state(store, address().origin().clone(), &TestAuth::SignedOut)?;
    session.store_sign_in(credentials(ANA_TOKEN, "refresh-ana"))?;
    let other = ServerAddress::new("https://other.example")?;
    let world = World::at(secrets, Arc::new(session), other)?;
    let result = world.sign_out.run().await;
    Ok(facts([
        format!("result {result:?}"),
        format!("logouts {}", world.requests("/auth/logout").len()),
        format!("entries {}", world.entries()),
    ]))
}

#[test]
fn credentials_of_another_server_are_not_sent_and_the_sign_out_still_completes() {
    let seen = run(foreign_credentials()).expect("scenario");
    assert_eq!(seen, ["result Cleared", "logouts 0", "entries 0"]);
}

/// A sign-out the server answers with `logout`, and what was sent for it.
async fn refused_logout(logout: usize) -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    world.net.logout.store(logout, Ordering::SeqCst);
    let result = world.sign_out.run().await;
    let refreshes = world.requests("/auth/refresh");
    let refreshes = refreshes.iter().map(|each| text_of(each, "cookie"));
    let mut seen = facts([
        format!("result {result:?}"),
        format!("auth {}", auth_of(&world.session)),
        format!("entries {}", world.entries()),
    ]);
    seen.extend(refreshes.map(|cookie| format!("refresh {cookie}")));
    seen.extend(logouts_of(&world));
    Ok(seen)
}

fn with_ana(rest: &[&str]) -> Facts {
    let local = ["result Cleared", "auth signed out", "entries 0"];
    let all = local.iter().chain(rest);
    all.map(|line| line.replace("ANA", ANA_TOKEN)).collect()
}

#[test]
fn a_logout_with_an_expired_access_token_is_sent_again_with_a_renewed_pair_that_is_not_kept() {
    let seen = run(refused_logout(3)).expect("scenario");
    let expected = with_ana(&[
        "refresh refreshToken=refresh-ana",
        "GET Bearer ANA, refreshToken=refresh-ana",
        "GET Bearer renewed-access, refreshToken=renewed-refresh",
    ]);
    assert_eq!(seen, expected);
}

#[test]
fn a_logout_whose_refresh_token_is_refused_too_ends_there() {
    let seen = run(refused_logout(4)).expect("scenario");
    let expected = with_ana(&[
        "refresh refreshToken=refresh-ana",
        "GET Bearer ANA, refreshToken=refresh-ana",
    ]);
    assert_eq!(seen, expected);
}

#[test]
fn a_logout_of_a_session_that_is_over_on_the_server_is_not_refreshed_or_repeated() {
    let seen = run(refused_logout(1)).expect("scenario");
    let expected = with_ana(&["GET Bearer ANA, refreshToken=refresh-ana"]);
    assert_eq!(seen, expected);
}

// ---- the window of "may remain" ----

async fn may_remain_then_stop() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    std::fs::write(world.dir.path().join("bootstrap.json"), b"not json")?;
    world.break_store(2);
    let result = world.sign_out.run().await;
    // The process stops here: a cold start reads the same store and the same unreadable file.
    let started = start(ClearSessionPending::None, &world.config);
    Ok(facts([
        format!("result {result:?}"),
        format!("start {started:?}"),
        format!("cold {}", auth_of(&world.cold_start()?)),
    ]))
}

#[test]
fn after_may_remain_a_stop_leaves_the_old_tokens_for_the_next_start() {
    let seen = run(may_remain_then_stop()).expect("scenario");
    assert_eq!(seen, ["result MayRemain", "start Ok(())", "cold signed in"]);
}

fn seed_lists(world: &World) -> Outcome {
    let connection = world.database.connection();
    let seeded = connection.execute_batch(
        "INSERT INTO content_tag_list (owner, id, name, position) \
             VALUES ('123e4567-e89b-12d3-a456-426614174000', 't1', 'Action', 0); \
         INSERT INTO content_list_loads (owner, list, cached_at) \
             VALUES ('123e4567-e89b-12d3-a456-426614174000', 'tags', 0);",
    );
    drop(connection);
    Ok(seeded?)
}

/// The world is built and the other user signs in before the watcher task ever runs: the
/// runtime is single-threaded and nothing is awaited in between.
async fn sign_in_before_the_watcher_runs() -> Result<Facts, Box<dyn Error>> {
    let world = World::new()?;
    seed_lists(&world)?;
    world
        .session
        .store_sign_in(credentials(BRUNO_TOKEN, "refresh-bruno"))?;
    until(|| world.rows("content_tag_list").is_ok_and(|rows| rows == 0)).await?;
    Ok(facts([format!(
        "loads {}",
        world.rows("content_list_loads")?
    )]))
}

#[test]
fn a_user_who_signs_in_before_the_watcher_first_runs_is_still_a_change() {
    let seen = gatuno_testkit::block_on_paused(sign_in_before_the_watcher_runs())
        .expect("runtime")
        .expect("scenario");
    assert_eq!(seen, ["loads 0"]);
}
