//! The lifecycle and network wiring (#588) on the paused-time runner (#591). It builds the real
//! `gatuno-device`, `gatuno-session`, `gatuno-http` and `gatuno-images`; only the refresh port of the session
//! and the transport of the client are scripted, and the test asserts the calls by what those
//! two record.

use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use gatuno_app::wiring::{self, Entries, Wiring};
use gatuno_core::{ServerOrigin, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_images::{Directories, ImageResource, Images};
use gatuno_session::{Clock, RefreshOutcome, RefreshPort, Session, TestAuth, TestWiring, Token};
use gatuno_store::Migrations;
use gatuno_testkit::time::{Instant, sleep};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, block_on_paused, in_memory_store};
use http::{HeaderMap, StatusCode};
use tempfile::TempDir;
use tokio::runtime::Handle;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "https://gatuno.example";
const EPOCH: u64 = 1_000_000;

/// What the two scripted seams saw, in one order: `"refresh"` or `"probe"`.
type Log = Arc<Mutex<Vec<&'static str>>>;

fn note(log: &Log, entry: &'static str) {
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(entry);
}

#[derive(Debug)]
struct RuntimeClock(Instant);

impl Clock for RuntimeClock {
    fn now_secs(&self) -> u64 {
        EPOCH.saturating_add(self.0.elapsed().as_secs())
    }
}

/// A refresh port that records each call and never renews.
#[derive(Debug)]
struct RecordingPort(Log);

#[async_trait::async_trait]
impl RefreshPort for RecordingPort {
    async fn refresh(&self, _origin: &ServerOrigin, _token: &Token) -> RefreshOutcome {
        note(&self.0, "refresh");
        RefreshOutcome::Transient
    }
}

struct World {
    device: Device,
    http: Arc<Http>,
    images: Arc<Images>,
    log: Log,
    _directory: TempDir,
    // Dropped last: it stops the tasks.
    _wiring: Wiring,
}

impl World {
    fn log(&self) -> Vec<&'static str> {
        self.log
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The probes the transport got.
    fn probes(&self) -> usize {
        self.http.recorded().len()
    }

    fn set(&self, state: AppState) {
        self.device
            .set_lifecycle(state, ElapsedRealtime::from_millis(0));
    }
}

/// An image that never gets an answer, from a server that is there.
const BROKEN: &str = "/broken.png";

/// Answers every request but the one for [`BROKEN`], and logs it as a probe.
fn probe_answer(log: Log) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync {
    move |sent| Box::pin(std::future::ready(reply_to(&sent, &log)))
}

fn reply_to(sent: &SentRequest, log: &Log) -> Result<WireResponse, TransportFailure> {
    if sent.url.path() == BROKEN {
        return Err(TransportFailure::Transient);
    }
    note(log, "probe");
    Ok(answer())
}

fn answer() -> WireResponse {
    WireResponse {
        status: StatusCode::OK,
        headers: HeaderMap::new(),
        body: Bytes::new(),
    }
}

fn session(
    log: &Log,
    expires_after: u64,
    handle: &Handle,
) -> Result<(Arc<Session>, ServerOrigin), Box<dyn Error>> {
    let origin = ServerOrigin::new(SERVER)?;
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: vec![],
        expires_at: EPOCH.saturating_add(expires_after),
    };
    let clock = Arc::new(RuntimeClock(Instant::now()));
    let port = Arc::new(RecordingPort(Arc::clone(log)));
    let wiring = TestWiring::new(origin.clone(), port, clock).scheduled_on(handle);
    let store = Arc::new(FakeSecretStore::new());
    Ok((
        Arc::new(Session::with_refresh(store, &auth, wiring)?),
        origin,
    ))
}

fn device(start: AppState) -> Device {
    Device::with_port(
        Arc::new(FakeBiometricPrompt::new()),
        StartValues {
            lifecycle: Lifecycle {
                state: start,
                elapsed: ElapsedRealtime::from_millis(0),
            },
            network: NetworkKind::Unmetered,
            can_authenticate: CanAuthenticate::Nothing,
        },
    )
}

fn images(http: &Arc<Http>) -> Result<(Arc<Images>, TempDir), Box<dyn Error>> {
    let directory = TempDir::new()?;
    let directories = Directories {
        covers: directory.path().join("covers"),
        pages: directory.path().join("pages"),
    };
    let database = Arc::new(in_memory_store(&[Images::set()])?);
    let images = Images::build(directories, database, Arc::clone(http));
    Ok((Arc::new(images), directory))
}

/// A world whose token expires `expires_after` seconds from the start.
fn world(
    start: AppState,
    reachability: Reachability,
    expires_after: u64,
) -> Result<World, Box<dyn Error>> {
    let log = Log::default();
    let handle = Handle::try_current()?;
    let (session, origin) = session(&log, expires_after, &handle)?;
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let script = probe_answer(Arc::clone(&log));
    let http = Arc::new(Http::with_reachability(config, reachability, script));
    let device = device(start);
    let (images, directory) = images(&http)?;
    let entries = Entries::new(session, Arc::clone(&http), Arc::clone(&images));
    let running = wiring::start(&handle, &device, &entries);
    Ok(World {
        device,
        http,
        images,
        log,
        _directory: directory,
        _wiring: running,
    })
}

async fn secs(seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
}

async fn millis(millis: u64) {
    sleep(Duration::from_millis(millis)).await;
}

fn run<T>(scenario: impl Future<Output = Result<T, Box<dyn Error>>>) -> Result<T, Box<dyn Error>> {
    block_on_paused(scenario)?
}

#[test]
fn a_foreground_start_leaves_the_schedule_running() {
    let log = run(async {
        let world = world(AppState::Foreground, Reachability::Reachable, 600)?;
        secs(545).await;
        Ok(world.log())
    })
    .expect("scenario");
    assert_eq!(log, ["refresh"]);
}

#[test]
fn a_start_in_the_background_pauses_the_session() {
    // AUTH-C14: nothing is refreshed at 540 s, and nothing after the token expired.
    let log = run(async {
        let world = world(AppState::Background, Reachability::Reachable, 600)?;
        secs(700).await;
        Ok(world.log())
    })
    .expect("scenario");
    assert!(log.is_empty(), "{log:?}");
}

#[test]
fn a_change_to_background_pauses_the_session() {
    // AUTH-C14.
    let log = run(async {
        let world = world(AppState::Foreground, Reachability::Reachable, 600)?;
        secs(10).await;
        world.set(AppState::Background);
        secs(700).await;
        Ok(world.log())
    })
    .expect("scenario");
    assert!(log.is_empty(), "{log:?}");
}

#[test]
fn a_change_to_foreground_resumes_http_first_and_the_session_second() {
    // AUTH-C14, SYNC-O3: resuming inside the window refreshes at once.
    let (paused, resumed) = run(async {
        let world = world(AppState::Background, Reachability::Reachable, 600)?;
        secs(550).await;
        let paused = world.log();
        world.set(AppState::Foreground);
        millis(10).await;
        Ok((paused, world.log()))
    })
    .expect("scenario");
    assert!(paused.is_empty());
    assert_eq!(resumed, ["probe", "refresh"]);
}

#[test]
fn a_background_followed_at_once_by_a_foreground_still_resumes() {
    // The watch merges the two into one foreground: the foreground entries run all the same.
    let log = run(async {
        let world = world(AppState::Foreground, Reachability::Reachable, 600)?;
        secs(550).await;
        // The merged value never paused the session, so its resume entry changes nothing a
        // port could see; the probe of the "resumed" entry is what shows the entries ran.
        let before = world.log();
        world.set(AppState::Background);
        world.set(AppState::Foreground);
        millis(10).await;
        Ok((before, world.log()))
    })
    .expect("scenario");
    assert_eq!(log.0, ["refresh"]);
    assert_eq!(log.1, ["refresh", "probe"]);
}

#[test]
fn a_background_and_a_foreground_the_task_sees_apart_give_pause_resumed_resume() {
    let log = run(async {
        let world = world(AppState::Foreground, Reachability::Reachable, 600)?;
        secs(550).await;
        world.set(AppState::Background);
        millis(1).await;
        let paused = world.log();
        world.set(AppState::Foreground);
        millis(10).await;
        Ok((paused, world.log()))
    })
    .expect("scenario");
    assert_eq!(log.0, ["refresh"]);
    assert_eq!(log.1, ["refresh", "probe", "refresh"]);
}

#[test]
fn a_burst_of_network_changes_gives_one_probe_a_second_after_the_last() {
    // SYNC-O3.
    let counts = run(async {
        let world = world(AppState::Foreground, Reachability::Reachable, 100_000)?;
        world.device.set_network(NetworkKind::Metered);
        millis(500).await;
        world.device.set_network(NetworkKind::Unmetered);
        millis(400).await;
        world.device.set_network(NetworkKind::Metered);
        millis(900).await;
        let inside = world.probes();
        millis(200).await;
        let after = world.probes();
        secs(5).await;
        world.device.set_network(NetworkKind::None);
        secs(2).await;
        Ok((inside, after, world.probes()))
    })
    .expect("scenario");
    assert_eq!(counts, (0, 1, 2));
}

impl World {
    /// Whether the broken image may be asked for again within a minute.
    async fn may_ask_again(&self) -> bool {
        let source = BROKEN.to_owned();
        let wait = self.images.may_ask_again(ImageResource::Url { source });
        let waited = gatuno_testkit::time::timeout(Duration::from_secs(60), wait).await;
        waited.unwrap_or(false)
    }
}

#[test]
fn a_change_to_another_network_lets_a_broken_image_be_asked_again_and_a_loss_does_not() {
    let again = run(async {
        let world = world(AppState::Foreground, Reachability::Reachable, 100_000)?;
        let source = BROKEN.to_owned();
        let asked = world.images.path(ImageResource::Url { source }).await;
        assert!(asked.is_err());
        let before = world.may_ask_again().await;
        world.device.set_network(NetworkKind::None);
        let lost = world.may_ask_again().await;
        world.device.set_network(NetworkKind::Metered);
        Ok((before, lost, world.may_ask_again().await))
    })
    .expect("scenario");
    assert_eq!(again, (false, false, true));
}

#[test]
fn a_return_to_reachable_refreshes_an_expired_token_and_unreachable_calls_nothing() {
    // AUTH-C20. Paused in the background, so only the reachability can refresh.
    let (start, unreachable, reachable) = run(async {
        let world = world(AppState::Background, Reachability::Reachable, 600)?;
        secs(700).await;
        let start = world.log();
        world.http.set_reachability(Reachability::Unreachable);
        millis(10).await;
        let unreachable = world.log();
        world.http.set_reachability(Reachability::Reachable);
        millis(10).await;
        Ok((start, unreachable, world.log()))
    })
    .expect("scenario");
    // The first value (reachable) with a token that has not expired refreshes nothing.
    assert!(start.is_empty(), "{start:?}");
    assert!(unreachable.is_empty());
    assert_eq!(reachable, ["refresh"]);
}

#[test]
fn a_refresh_that_fails_does_not_stop_the_wiring() {
    let log = run(async {
        let world = world(AppState::Background, Reachability::Reachable, 0)?;
        millis(10).await;
        // The port answered transiently; the wiring still acts on the next signals.
        world.set(AppState::Foreground);
        millis(10).await;
        world.device.set_network(NetworkKind::None);
        secs(2).await;
        Ok(world.log())
    })
    .expect("scenario");
    assert_eq!(log.iter().filter(|entry| **entry == "probe").count(), 2);
    assert!(log.contains(&"refresh"));
}
