//! The sign-out sequence over the real crates (#555): the real `gatuno-session` over the fake
//! secret store, the real `gatuno-http` over its scripted transport, `gatuno-realtime` over its
//! test constructor, and `gatuno-progress`, `gatuno-account` and `gatuno-content` over an
//! in-memory store. The bootstrap file is on a temporary directory.

#![cfg(test)]

use std::error::Error;
use std::future::{Future, pending};
use std::sync::atomic::{AtomicBool, Ordering};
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
use gatuno_content::{ChapterKind, Content, ContentError, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, DeviceId, ServerAddress, ServerOrigin, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_http::{
    Config as HttpConfig, Http, Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_progress::{Cancelled, Progress, Save, Target, WriteError};
use gatuno_realtime::{Config as RealtimeConfig, Realtime};
use gatuno_session::{
    AuthState, Clock, Credentials, Owner, RefreshOutcome, RefreshPort, RefreshedTokens,
    SecretStore, Session, TestAuth, TestWiring, Token,
};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, block_on, in_memory_store};
use http::{HeaderMap, StatusCode};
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

fn answer(offline: &AtomicBool, request: &SentRequest) -> Reply {
    if offline.load(Ordering::SeqCst) {
        return Err(TransportFailure::Offline);
    }
    match request.url.path() {
        "/health/liveness" => Ok(wire(200, "")),
        "/auth/logout" => Ok(wire(204, "")),
        "/tags" => Ok(wire(200, TAGS)),
        "/authors" => Ok(wire(200, NO_LIST)),
        "/users/me" => Ok(wire(200, PROFILE)),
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
    offline: Arc<AtomicBool>,
    sign_out: SignOut,
}

/// What the world is built over besides the session.
struct Wiring {
    http: Arc<Http>,
    database: Arc<Database>,
    content: Arc<Content>,
    progress: Arc<Progress>,
    ports: Ports,
}

fn ready(reply: Reply) -> ReplyFuture {
    Box::pin(std::future::ready(reply))
}

fn client(session: &Arc<Session>, offline: &Arc<AtomicBool>) -> Arc<Http> {
    let config = HttpConfig::new(Arc::clone(session), Some(address()), DEVICE);
    let reply = Arc::clone(offline);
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

fn wiring(
    session: &Arc<Session>,
    config: &Config,
    (http, file): (Arc<Http>, BootstrapFile),
) -> Result<Wiring, Box<dyn Error>> {
    let sets = [Account::set(), Content::set(), Progress::set()];
    let database = Arc::new(in_memory_store(&sets)?);
    let (account, content, progress) = domains(session, config, (&http, &database));
    let realtime = RealtimeConfig::new(Arc::clone(session), Some(address()), DEVICE);
    let realtime = Realtime::with_connector(realtime, |_| Box::pin(pending()));
    let ports = Ports::over(Backing {
        session: Arc::clone(session),
        secrets: Arc::clone(&config.secret_store),
        file,
        http: Arc::clone(&http),
        realtime: Arc::new(realtime),
        account,
        content: Arc::clone(&content),
        progress: Arc::clone(&progress),
        engine: None,
    });
    Ok(Wiring {
        http,
        database,
        content,
        progress,
        ports,
    })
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
        let dir = tempfile::tempdir()?;
        let store: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(&secrets);
        let config = config_in(&dir, store);
        let offline = Arc::new(AtomicBool::new(false));
        let http = client(&session, &offline);
        let file = BootstrapFile::new(&config);
        let built = wiring(&session, &config, (http, file.clone()))?;
        let signals = Signals {
            auth: session.auth_state(),
            saved_sign_ins: session.saved_sign_ins(),
            session_ended: session.session_ended(),
        };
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
            offline,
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
    world.offline.store(true, Ordering::SeqCst);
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
    world.offline.store(true, Ordering::SeqCst);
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
