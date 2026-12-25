//! The reachability value: on the paused-time runner (#591) with the scripted transport as the
//! probe, and over reqwest against the `HttpMock` of the testkit with no timing assertion.

use std::error::Error;
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ServerOrigin, UserId};
use gatuno_http::constants::{PROBE_BACKOFF, RECEIVE_TIMEOUT, STABLE_PERIOD};
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, Watch, WireResponse,
};
use gatuno_session::{Cookies, Secret, Session, TestAuth};
use gatuno_testkit::time::{Instant, sleep, timeout};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, block_on_paused};
use http::{HeaderMap, StatusCode};

const SERVER: &str = "https://gatuno.example";
const HEALTH: &str = "/health/liveness";
const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
/// The scripted status that means the connection fails.
const OFFLINE: u16 = 0;
/// The scripted status that means a timeout.
const TIMEOUT: u16 = 1;
/// The scripted status that means a refused certificate.
const BAD_CERTIFICATE: u16 = 2;
/// The scripted status that means no answer.
const SILENT: u16 = 3;
/// The scripted status that means no answer until the receive timeout.
const HANGING: u16 = 4;
/// Past the instant a timer is due.
const TICK: Duration = Duration::from_millis(10);

/// The scripted server: what the health endpoint and every other route answer, and when each
/// probe arrived.
#[derive(Debug)]
struct Server {
    health: AtomicU16,
    routes: AtomicU16,
    probes: Mutex<Vec<Instant>>,
}

impl Server {
    fn new(health: u16) -> Arc<Self> {
        Arc::new(Self {
            health: AtomicU16::new(health),
            routes: AtomicU16::new(200),
            probes: Mutex::new(Vec::new()),
        })
    }

    fn answer(&self, sent: &SentRequest) -> ReplyFuture {
        let status = match sent.url.path() {
            HEALTH => self.note_probe(),
            _ => self.routes.load(Ordering::SeqCst),
        };
        reply(status)
    }

    /// Records a probe and returns what the health endpoint answers.
    fn note_probe(&self) -> u16 {
        self.probes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Instant::now());
        self.health.load(Ordering::SeqCst)
    }

    fn health(&self, status: u16) {
        self.health.store(status, Ordering::SeqCst);
    }

    fn routes(&self, status: u16) {
        self.routes.store(status, Ordering::SeqCst);
    }

    fn probes(&self) -> Vec<Instant> {
        self.probes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn count(&self) -> usize {
        self.probes().len()
    }
}

async fn hang() -> Result<WireResponse, TransportFailure> {
    sleep(RECEIVE_TIMEOUT).await;
    Err(TransportFailure::Transient)
}

fn reply(status: u16) -> ReplyFuture {
    Box::pin(async move {
        match status {
            OFFLINE => Err(TransportFailure::Offline),
            TIMEOUT => Err(TransportFailure::Transient),
            BAD_CERTIFICATE => Err(TransportFailure::Tls),
            SILENT => std::future::pending().await,
            HANGING => hang().await,
            code => Ok(WireResponse {
                status: StatusCode::from_u16(code).unwrap_or(StatusCode::OK),
                headers: HeaderMap::new(),
                body: Bytes::new(),
            }),
        }
    })
}

fn try_session(origin: &ServerOrigin) -> Result<Arc<Session>, Box<dyn Error>> {
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let store = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(store, origin.clone(), &auth)?;
    session.store_cookies(Cookies::new(
        origin.clone(),
        Secret::new(b"sid=abc".to_vec()),
    ))?;
    Ok(Arc::new(session))
}

fn try_config(base: Option<&str>) -> Result<Config, Box<dyn Error>> {
    let session = try_session(&ServerOrigin::new(SERVER)?)?;
    let base = base.map(ServerOrigin::new).transpose()?;
    Ok(Config::new(session, base.map(Into::into), "device-1"))
}

macro_rules! config {
    ($base:expr) => {
        try_config($base).expect("setup")
    };
}
macro_rules! run {
    ($future:expr) => {
        block_on_paused($future).expect("runtime")
    };
}

fn script(server: &Arc<Server>) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + use<> {
    let server = Arc::clone(server);
    move |sent| server.answer(&sent)
}

/// A client on the server, after its probe of the start.
async fn started(server: &Arc<Server>, config: Config) -> Http {
    let http = Http::with_transport(config, script(server));
    sleep(TICK).await;
    http
}

/// The next value and how long it took, `None` when none came within ten minutes.
async fn next(watch: &mut Watch<Reachability>) -> (Option<Reachability>, Duration) {
    let start = Instant::now();
    let value = timeout(Duration::from_secs(600), watch.changed()).await;
    (value.ok().flatten(), start.elapsed())
}

async fn get(http: &Http) {
    drop(http.get("/books").send().await);
}

fn now_of(http: &Http) -> Reachability {
    http.reachability().current()
}

fn gaps(instants: &[Instant]) -> Vec<u64> {
    instants
        .windows(2)
        .filter_map(|pair| Some(pair.get(1)?.duration_since(*pair.first()?).as_secs()))
        .collect()
}

fn assert_no_credentials(headers: &HeaderMap) {
    let sent = ["authorization", "cookie", "x-device-id"]
        .iter()
        .any(|name| headers.contains_key(*name));
    assert!(!sent, "credentials were sent");
}

#[test]
fn the_server_is_probed_at_start_and_not_again_while_it_answers() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        sleep(Duration::from_secs(600)).await;
        assert_eq!(server.count(), 1);
        assert_eq!(now_of(&http), Reachability::Reachable);
    });
}

#[test]
fn the_probe_carries_no_credentials() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        let record = http.recorded();
        let probe = record.first().expect("no probe");
        assert_eq!(probe.url.as_str(), "https://gatuno.example/health/liveness");
        assert_no_credentials(&probe.headers);
    });
}

#[test]
fn a_failed_probe_at_start_flips_the_value() {
    run!(async {
        let server = Server::new(503);
        let http = started(&server, config!(Some(SERVER))).await;
        assert_eq!(now_of(&http), Reachability::Unreachable);
    });
}

#[test]
fn a_failure_to_connect_flips_at_once_and_a_probe_confirms() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        server.health(OFFLINE);
        server.routes(OFFLINE);
        get(&http).await;
        assert_eq!(now_of(&http), Reachability::Unreachable);
        assert_eq!(server.count(), 1);
        sleep(TICK).await;
        assert_eq!(server.count(), 2);
    });
}

async fn keeps_the_value(answer: u16) {
    let server = Server::new(200);
    let http = started(&server, config!(Some(SERVER))).await;
    server.routes(answer);
    get(&http).await;
    sleep(TICK).await;
    assert_eq!(now_of(&http), Reachability::Reachable);
    assert_eq!(server.count(), 1);
}

#[test]
fn a_refused_certificate_and_an_error_status_do_not_flip() {
    for answer in [BAD_CERTIFICATE, 401, 404, 500] {
        run!(keeps_the_value(answer));
    }
}

/// A timeout or a gateway answer, then a probe that passes: the value stays.
async fn probes_and_stays(server: &Server, http: &Http, status: u16) {
    server.routes(status);
    get(http).await;
    assert_eq!(now_of(http), Reachability::Reachable);
    sleep(TICK).await;
    assert_eq!(server.count(), 2);
    assert_eq!(now_of(http), Reachability::Reachable);
}

async fn probes_and_decides(status: u16) {
    let server = Server::new(200);
    let http = started(&server, config!(Some(SERVER))).await;
    probes_and_stays(&server, &http, status).await;
    server.health(status);
    get(&http).await;
    sleep(TICK).await;
    assert_eq!(now_of(&http), Reachability::Unreachable);
}

#[test]
fn a_timeout_or_a_gateway_error_only_probes_and_the_probe_decides() {
    for status in [TIMEOUT, 502, 503, 504] {
        run!(probes_and_decides(status));
    }
}

#[test]
fn another_host_says_nothing_about_the_server() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        server.routes(OFFLINE);
        drop(http.get("https://images.example/cover.png").send().await);
        assert_eq!(now_of(&http), Reachability::Reachable);
    });
}

#[test]
fn the_probe_backs_off_by_each_step_up_to_the_cap() {
    assert_eq!(PROBE_BACKOFF.map(|step| step.as_secs()), [2, 4, 8, 16, 30]);
    assert_eq!(STABLE_PERIOD, Duration::from_secs(2));
    run!(async {
        let server = Server::new(OFFLINE);
        let _http = started(&server, config!(Some(SERVER))).await;
        sleep(Duration::from_secs(91)).await;
        assert_eq!(gaps(&server.probes()), [2, 4, 8, 16, 30, 30]);
    });
}

#[test]
fn reachable_is_reported_after_the_stable_period_and_its_probe() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = started(&server, config!(Some(SERVER))).await;
        let mut watch = http.reachability();
        server.health(200);
        let (value, waited) = next(&mut watch).await;
        assert_eq!(value, Some(Reachability::Reachable));
        // The first backoff step, then the stable period.
        assert_eq!((waited + TICK).as_secs(), 4);
        assert_eq!(gaps(&server.probes()), [2, 2]);
        sleep(Duration::from_secs(600)).await;
        assert_eq!(server.count(), 3);
    });
}

#[test]
fn a_flap_inside_the_stable_period_is_not_reported() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = started(&server, config!(Some(SERVER))).await;
        let mut watch = http.reachability();
        server.health(200);
        sleep(PROBE_BACKOFF[0]).await;
        assert_eq!(server.count(), 2);
        server.health(OFFLINE);
        let early = timeout(Duration::from_secs(60), watch.changed()).await;
        assert!(early.is_err(), "a flap was reported");
        // The backoff went on from where it was.
        assert_eq!(gaps(&server.probes()).get(..4), Some(&[2, 2, 4, 8][..]));
    });
}

#[test]
fn a_failure_to_connect_inside_the_stable_period_cancels_it() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = started(&server, config!(Some(SERVER))).await;
        server.health(200);
        sleep(PROBE_BACKOFF[0]).await;
        server.routes(OFFLINE);
        get(&http).await;
        sleep(STABLE_PERIOD).await;
        assert_eq!(now_of(&http), Reachability::Unreachable);
        assert_eq!(server.count(), 2);
    });
}

/// The end of a stable period with a timeout in it, when the health endpoint answers `health`.
async fn settles_after_a_timeout(health: u16) -> Reachability {
    let server = Server::new(OFFLINE);
    let http = started(&server, config!(Some(SERVER))).await;
    server.health(200);
    sleep(PROBE_BACKOFF[0]).await;
    server.routes(TIMEOUT);
    get(&http).await;
    server.health(health);
    assert_eq!(now_of(&http), Reachability::Unreachable);
    sleep(STABLE_PERIOD).await;
    assert_eq!(server.count(), 3);
    now_of(&http)
}

#[test]
fn a_timeout_inside_the_stable_period_leaves_the_answer_to_its_probe() {
    let healthy = run!(settles_after_a_timeout(200));
    assert_eq!(healthy, Reachability::Reachable);
    let hanging = run!(settles_after_a_timeout(TIMEOUT));
    assert_eq!(hanging, Reachability::Unreachable);
}

#[test]
fn a_good_answer_while_unreachable_starts_the_stable_period() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = started(&server, config!(Some(SERVER))).await;
        sleep(Duration::from_secs(14)).await;
        let before = server.count();
        server.health(200);
        get(&http).await;
        assert_eq!(now_of(&http), Reachability::Unreachable);
        let (value, waited) = next(&mut http.reachability()).await;
        assert_eq!(value, Some(Reachability::Reachable));
        assert_eq!(waited.as_secs(), 2);
        assert_eq!(server.count(), before.saturating_add(1));
    });
}

/// Three requests, one after the other, that each wait for the receive timeout.
async fn three_slow_requests(http: &Http) {
    for _request in 0..3 {
        get(http).await;
    }
}

#[test]
fn slow_requests_to_a_healthy_server_tell_the_watchers_nothing() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        let mut watch = http.reachability();
        server.routes(HANGING);
        three_slow_requests(&http).await;
        assert_eq!(next(&mut watch).await.0, None);
        assert_eq!(now_of(&http), Reachability::Reachable);
        assert_eq!(server.count(), 4);
    });
}

async fn get_after(http: &Http, seconds: u64) {
    sleep(Duration::from_secs(seconds)).await;
    get(http).await;
}

/// The requests end one second apart, so the later ones time out while the probe the first one
/// started runs. They must not start it over, or a server that hangs would stay reachable.
#[test]
fn a_server_that_hangs_everywhere_is_unreachable_after_one_probe() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        let mut watch = http.reachability();
        server.health(HANGING);
        server.routes(HANGING);
        let ((value, waited), (), (), ()) = tokio::join!(
            next(&mut watch),
            get_after(&http, 0),
            get_after(&http, 1),
            get_after(&http, 2)
        );
        assert_eq!(value, Some(Reachability::Unreachable));
        // The request, then its probe.
        assert_eq!(waited, RECEIVE_TIMEOUT.saturating_mul(2));
        assert_eq!(server.count(), 2);
    });
}

#[test]
fn a_late_subscriber_sees_the_current_value() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = started(&server, config!(Some(SERVER))).await;
        assert_eq!(http.reachability().current(), Reachability::Unreachable);
    });
}

/// The entry probes at once, and the next probe comes one first step later.
async fn restarts_the_backoff(server: &Server, http: &Http, entry: fn(&Http)) {
    let before = server.count();
    entry(http);
    sleep(TICK).await;
    assert_eq!(server.count(), before.saturating_add(1));
    sleep(PROBE_BACKOFF[0]).await;
    assert_eq!(server.count(), before.saturating_add(2));
}

async fn probes_and_restarts(entry: fn(&Http)) {
    let server = Server::new(200);
    let http = started(&server, config!(Some(SERVER))).await;
    server.health(OFFLINE);
    entry(&http);
    sleep(TICK).await;
    assert_eq!(server.count(), 2);
    assert_eq!(now_of(&http), Reachability::Unreachable);
    sleep(Duration::from_secs(40)).await;
    restarts_the_backoff(&server, &http, entry).await;
}

#[test]
fn network_changed_and_resumed_probe_at_once_and_restart_the_backoff() {
    for entry in [Http::network_changed, Http::resumed] {
        run!(probes_and_restarts(entry));
    }
}

#[test]
fn an_entry_replaces_a_probe_that_has_no_answer() {
    run!(async {
        let server = Server::new(SILENT);
        let http = started(&server, config!(Some(SERVER))).await;
        server.health(503);
        http.network_changed();
        sleep(TICK).await;
        assert_eq!(server.count(), 2);
        assert_eq!(now_of(&http), Reachability::Unreachable);
    });
}

#[test]
fn with_no_server_nothing_probes_until_the_base_url_is_set() {
    run!(async {
        let server = Server::new(503);
        let http = started(&server, config!(None)).await;
        http.network_changed();
        http.resumed();
        sleep(Duration::from_secs(600)).await;
        assert_eq!(server.count(), 0);
        assert_eq!(now_of(&http), Reachability::Reachable);
        http.set_base_url(ServerOrigin::new(SERVER).expect("origin").into())
            .expect("first");
        sleep(TICK).await;
        assert_eq!(server.count(), 1);
        assert_eq!(now_of(&http), Reachability::Unreachable);
    });
}

#[test]
fn the_test_constructor_starts_with_the_chosen_value_and_the_test_entry_sets_it() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = Http::with_reachability(
            config!(Some(SERVER)),
            Reachability::Reachable,
            script(&server),
        );
        sleep(Duration::from_secs(60)).await;
        assert_eq!(server.count(), 0);
        http.set_reachability(Reachability::Unreachable);
        assert_eq!(now_of(&http), Reachability::Unreachable);
        http.set_reachability(Reachability::Reachable);
        assert_eq!(now_of(&http), Reachability::Reachable);
        sleep(Duration::from_secs(60)).await;
        assert_eq!(server.count(), 0);
    });
}

#[test]
fn a_client_started_unreachable_probes_after_the_first_step() {
    run!(async {
        let server = Server::new(200);
        let http =
            Http::with_reachability(config!(None), Reachability::Unreachable, script(&server));
        assert_eq!(now_of(&http), Reachability::Unreachable);
        http.set_base_url(ServerOrigin::new(SERVER).expect("origin").into())
            .expect("first");
        let (value, waited) = next(&mut http.reachability()).await;
        assert_eq!(value, Some(Reachability::Reachable));
        assert_eq!(waited.as_secs(), 2);
    });
}

#[test]
fn dropping_the_client_stops_the_probe() {
    run!(async {
        let server = Server::new(OFFLINE);
        let http = started(&server, config!(Some(SERVER))).await;
        let mut watch = http.reachability();
        drop(http);
        assert_eq!(next(&mut watch).await.0, None);
        assert_eq!(server.count(), 1);
    });
}

async fn serve(api: &HttpMock, route: &str, template: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(template)
        .mount(api.server())
        .await;
}

fn try_network_client(api: &HttpMock) -> Result<Http, Box<dyn Error>> {
    let origin = ServerOrigin::new(&api.uri())?;
    let config = Config::new(try_session(&origin)?, Some(origin.into()), "device-1");
    Ok(Http::build(config)?)
}

/// Waits for the flip the probe of the start causes, which may have happened already.
async fn until_unreachable(watch: &mut Watch<Reachability>) {
    if watch.current() == Reachability::Reachable {
        assert_eq!(watch.changed().await, Some(Reachability::Unreachable));
    }
}

#[test]
fn over_reqwest_the_probe_asks_the_health_endpoint_without_credentials() {
    block_on(async {
        let api = HttpMock::start().await;
        serve(&api, HEALTH, ResponseTemplate::new(503)).await;
        let http = try_network_client(&api).expect("setup");
        let mut watch = http.reachability();
        until_unreachable(&mut watch).await;
        let seen = api.server().received_requests().await.unwrap_or_default();
        let probe = seen.first().expect("no probe");
        assert_eq!(probe.url.path(), HEALTH);
        let sent = ["authorization", "cookie", "x-device-id"]
            .iter()
            .any(|name| probe.headers.contains_key(*name));
        assert!(!sent, "credentials were sent");
    })
    .expect("runtime");
}

#[test]
fn over_reqwest_a_slow_endpoint_leaves_a_healthy_server_reachable() {
    block_on(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(4));
        serve(&api, "/books", slow).await;
        let http = try_network_client(&api).expect("setup");
        let mut watch = http.reachability();
        get(&http).await;
        assert!(timeout(STABLE_PERIOD, watch.changed()).await.is_err());
        assert_eq!(now_of(&http), Reachability::Reachable);
        // The probe of the start, and the one the timeout asked for.
        assert_eq!(api.request_count(HEALTH).await, 2);
    })
    .expect("runtime");
}

#[test]
fn a_change_is_taken_once_and_without_a_wait() {
    run!(async {
        let server = Server::new(200);
        let http = started(&server, config!(Some(SERVER))).await;
        let mut watch = http.reachability();
        assert_eq!(watch.take_change(), None);
        http.set_reachability(Reachability::Unreachable);
        assert_eq!(watch.take_change(), Some(Reachability::Unreachable));
        assert_eq!(watch.take_change(), None);
    });
}
