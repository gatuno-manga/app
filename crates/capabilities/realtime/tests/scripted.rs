//! The rules of the client around a scripted connect function (#378): which broker a connect
//! goes to and with which credentials, the refusals without an attempt, the closed set of
//! outcomes, the generation rule and the subscriptions. No socket is opened.

use std::collections::VecDeque;
use std::error::Error;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use gatuno_core::{ServerAddress, ServerOrigin, UserId};
use gatuno_realtime::{
    Broker, Config, ConnectFailure, ConnectFuture, ConnectOutcome, ConnectReply, ConnectRequest,
    Link, LinkState, Realtime, Remote, Security, ServerAlreadySet, SubscribeError, Subscription,
};
use gatuno_session::{
    Clock, RefreshOutcome, RefreshPort, RefreshedTokens, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::{FakeSecretStore, block_on};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

type Failure = Box<dyn Error>;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const TOPIC: &str = "users/123e4567-e89b-12d3-a456-426614174000/reading-progress";
const SERVER: &str = "https://gatuno.example";
const DEVICE: &str = "device-1";
/// An unsigned token for `USER`, as a refresh gives it.
const RENEWED: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMX0.renewed";
/// A guard against a hang, never a wait the test relies on.
const STEP: Duration = Duration::from_secs(10);
const TLS: Broker = Broker::Advertised {
    port: 8884,
    security: Security::Tls,
};
const PLAIN: Broker = Broker::Advertised {
    port: 1883,
    security: Security::Plain,
};

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    Ok(block_on(future)?)
}

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}

async fn soon<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    Ok(timeout(STEP, future).await?)
}

/// A refresh port that answers from a script and counts the calls.
#[derive(Debug, Default)]
struct ScriptedPort {
    answers: Mutex<VecDeque<RefreshOutcome>>,
    calls: AtomicUsize,
}

#[async_trait::async_trait]
impl RefreshPort for ScriptedPort {
    async fn refresh(&self, _origin: &ServerOrigin, _refresh_token: &Token) -> RefreshOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.pop_front().unwrap_or(RefreshOutcome::Transient)
    }
}

#[derive(Debug)]
struct StoppedClock;

impl Clock for StoppedClock {
    fn now_secs(&self) -> u64 {
        0
    }
}

fn renewed() -> RefreshOutcome {
    RefreshOutcome::Renewed(RefreshedTokens {
        access: Token::new(RENEWED),
        refresh: Token::new("refresh-2"),
    })
}

fn signed_in() -> Result<TestAuth, Failure> {
    Ok(TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    })
}

/// A session in `auth` whose tokens `issuer` issued, refreshing through `port`.
fn try_session(
    issuer: &str,
    auth: &TestAuth,
    port: Arc<ScriptedPort>,
) -> Result<Arc<Session>, Failure> {
    let wiring = TestWiring::new(ServerOrigin::new(issuer)?, port, Arc::new(StoppedClock));
    let session = Session::with_refresh(Arc::new(FakeSecretStore::new()), auth, wiring)?;
    Ok(Arc::new(session))
}

/// The answers of the scripted connect function, in order, and a signal for each call.
struct Script {
    replies: Mutex<VecDeque<ConnectFuture>>,
    called: mpsc::UnboundedSender<()>,
}

impl Script {
    fn next(&self) -> ConnectFuture {
        // Nobody listens in most tests.
        self.called.send(()).ok();
        let mut replies = self.replies.lock().unwrap_or_else(PoisonError::into_inner);
        replies
            .pop_front()
            .unwrap_or_else(|| ready(Err(ConnectFailure::Network)))
    }
}

fn ready(reply: ConnectReply) -> ConnectFuture {
    Box::pin(async move { reply })
}

/// Counts a connect future that is dropped before it answered.
struct Unanswered(Arc<AtomicUsize>);

impl Drop for Unanswered {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A reply that stays pending until the test releases it, and the count of the times it was
/// dropped while it was pending: once at most.
fn held_counting(reply: ConnectReply) -> (ConnectFuture, oneshot::Sender<()>, Arc<AtomicUsize>) {
    let (release, released) = oneshot::channel::<()>();
    let dropped = Arc::new(AtomicUsize::new(0));
    let unanswered = Unanswered(Arc::clone(&dropped));
    let future = Box::pin(async move {
        // A dropped sender releases it too.
        released.await.ok();
        std::mem::forget(unanswered);
        reply
    });
    (future, release, dropped)
}

/// A reply that stays pending until the test releases it.
fn held(reply: ConnectReply) -> (ConnectFuture, oneshot::Sender<()>) {
    let (future, release, _dropped) = held_counting(reply);
    (future, release)
}

/// What a reply acts on in the middle of an attempt; the test fills it once the client exists.
type Slot<T> = Arc<OnceLock<T>>;

fn act_on<T>(slot: &OnceLock<T>, act: fn(&T)) {
    if let Some(value) = slot.get() {
        act(value);
    }
}

/// A reply that first runs `act`, so the act and the answer reach the client in one step.
fn acting<T: Send + Sync + 'static>(
    slot: &Slot<T>,
    act: fn(&T),
    reply: ConnectReply,
) -> ConnectFuture {
    let slot = Arc::clone(slot);
    Box::pin(async move {
        act_on(&slot, act);
        reply
    })
}

fn sign_out(session: &Arc<Session>) {
    session.detach();
}

fn disconnect(realtime: &Arc<Realtime>) {
    realtime.disconnect();
}

/// A client over a scripted connect function, and what the test watches it through.
struct Fixture {
    realtime: Arc<Realtime>,
    session: Arc<Session>,
    port: Arc<ScriptedPort>,
    called: mpsc::UnboundedReceiver<()>,
}

fn fixture_over(
    session: Arc<Session>,
    server: Option<&str>,
    replies: Vec<ConnectFuture>,
) -> Result<(Arc<Realtime>, mpsc::UnboundedReceiver<()>), Failure> {
    let (called, calls) = mpsc::unbounded_channel();
    let script = Script {
        replies: Mutex::new(replies.into()),
        called,
    };
    let address = server.map(ServerAddress::new).transpose()?;
    let config = Config::new(session, address, DEVICE);
    let realtime = Realtime::with_connector(config, move |_request| script.next());
    Ok((Arc::new(realtime), calls))
}

/// A signed-in client of `SERVER`.
fn fixture(replies: Vec<ConnectFuture>) -> Result<Fixture, Failure> {
    fixture_refreshing(replies, Vec::new())
}

fn fixture_refreshing(
    replies: Vec<ConnectFuture>,
    refreshes: Vec<RefreshOutcome>,
) -> Result<Fixture, Failure> {
    let port = Arc::new(ScriptedPort {
        answers: Mutex::new(refreshes.into()),
        calls: AtomicUsize::new(0),
    });
    let session = try_session(SERVER, &signed_in()?, Arc::clone(&port))?;
    let (realtime, called) = fixture_over(Arc::clone(&session), Some(SERVER), replies)?;
    Ok(Fixture {
        realtime,
        session,
        port,
        called,
    })
}

/// A signed-in client with one connection up, and the broker's end of it.
async fn connected() -> Result<(Fixture, Remote), Failure> {
    let (link, remote) = Link::scripted();
    let fixture = fixture(vec![ready(Ok(link))])?;
    match fixture.realtime.connect_once(TLS).await {
        ConnectOutcome::Connected => Ok((fixture, remote)),
        other => Err(format!("not connected: {other:?}").into()),
    }
}

fn text(payload: &[u8]) -> Option<String> {
    String::from_utf8(payload.to_vec()).ok()
}

/// Subscribes to `topic` while the broker's end grants it.
async fn subscribed(
    realtime: &Realtime,
    remote: &mut Remote,
    topic: &str,
) -> Result<Subscription<String>, Failure> {
    let (stream, granted) = tokio::join!(realtime.subscribe(topic, text), remote.grant_next());
    if granted.as_deref() != Some(topic) {
        return Err(format!("asked for {granted:?}").into());
    }
    Ok(stream?)
}

/// `count` connect calls, one after the other.
async fn attempts(realtime: &Realtime, count: usize) -> Vec<ConnectOutcome> {
    let mut outcomes = Vec::new();
    for _attempt in 0..count {
        outcomes.push(realtime.connect_once(TLS).await);
    }
    outcomes
}

async fn connecting(realtime: Arc<Realtime>) -> ConnectOutcome {
    realtime.connect_once(TLS).await
}

/// Why each of `topics` got no subscription, `None` for one that got it.
async fn refusals(realtime: &Realtime, topics: &[&str]) -> Vec<Option<SubscribeError>> {
    let mut refused = Vec::new();
    for topic in topics {
        refused.push(realtime.subscribe(topic, text).await.err());
    }
    refused
}

/// The broker's end goes away once the client has asked: a lost connection.
async fn lose(remote: Remote) {
    tokio::task::yield_now().await;
    drop(remote);
}

fn token_of(fixture: &Fixture) -> Result<Token, Failure> {
    let origin = ServerOrigin::new(SERVER)?;
    fixture
        .session
        .access_token_for(&origin)
        .ok_or_else(|| "no token".into())
}

fn passwords(realtime: &Realtime) -> Vec<String> {
    let sent = realtime.recorded();
    sent.iter()
        .map(|request| request.password.expose().to_owned())
        .collect()
}

#[test]
fn the_connect_goes_to_the_host_of_the_server_on_the_advertised_port() {
    run!(async {
        let fixture = fixture(Vec::new()).expect("fixture");
        fixture.realtime.connect_once(TLS).await;
        let sent = fixture.realtime.recorded();
        let request = sent.first().expect("one connect");
        assert_eq!(sent.len(), 1);
        assert_eq!(request.host, "gatuno.example");
        assert_eq!(request.port, 8884);
        assert_eq!(request.security, Security::Tls);
    });
}

/// The port of the server address is the api's, never the broker's.
#[test]
fn the_port_and_the_path_of_the_server_address_are_not_used() {
    run!(async {
        let port = Arc::new(ScriptedPort::default());
        let auth = signed_in().expect("auth");
        let session = try_session("http://10.0.2.2:3000", &auth, port).expect("session");
        let (realtime, _calls) =
            fixture_over(session, Some("http://10.0.2.2:3000/api"), Vec::new()).expect("client");
        realtime.connect_once(PLAIN).await;
        let sent = realtime.recorded();
        let request = sent.first().expect("one connect");
        assert_eq!((request.host.as_str(), request.port), ("10.0.2.2", 1883));
        assert_eq!(request.security, Security::Plain);
    });
}

#[test]
fn the_connect_authenticates_with_the_user_id_and_the_access_token() {
    run!(async {
        let fixture = fixture(Vec::new()).expect("fixture");
        fixture.realtime.connect_once(TLS).await;
        let sent = fixture.realtime.recorded();
        let request = sent.first().expect("one connect");
        assert_eq!(request.username, USER);
        assert_eq!(request.password, token_of(&fixture).expect("token"));
        assert_eq!(request.client_id, format!("gatuno_app_{USER}_{DEVICE}"));
    });
}

/// The debug print of a request is what a log line could hold by mistake.
#[test]
fn the_debug_print_of_a_request_does_not_show_the_token() {
    run!(async {
        let fixture = fixture(Vec::new()).expect("fixture");
        fixture.realtime.connect_once(TLS).await;
        let token = token_of(&fixture).expect("token");
        let printed = format!("{:?}", fixture.realtime.recorded());
        assert!(printed.contains("gatuno.example"));
        assert!(!printed.contains(token.expose()));
    });
}

#[test]
fn every_failure_has_its_own_outcome() {
    run!(async {
        let failures = [
            ConnectFailure::ConnectionRefused,
            ConnectFailure::Tls,
            ConnectFailure::Rejected,
            ConnectFailure::Network,
        ];
        let replies = failures.map(|failure| ready(Err(failure))).into();
        let fixture = fixture(replies).expect("fixture");
        let outcomes = attempts(&fixture.realtime, failures.len()).await;
        let expected = [
            ConnectOutcome::ConnectionRefused,
            ConnectOutcome::TlsFailed,
            ConnectOutcome::Rejected,
            ConnectOutcome::NetworkError,
        ];
        assert_eq!(outcomes, expected);
        assert_eq!(fixture.realtime.recorded().len(), 4);
    });
}

#[test]
fn no_broker_is_an_outcome_and_no_attempt() {
    run!(async {
        let fixture = fixture(Vec::new()).expect("fixture");
        let outcome = fixture.realtime.connect_once(Broker::None).await;
        assert_eq!(outcome, ConnectOutcome::NoBroker);
        assert!(fixture.realtime.recorded().is_empty());
    });
}

#[test]
fn an_https_server_with_a_plain_broker_is_refused_without_an_attempt() {
    run!(async {
        let fixture = fixture(Vec::new()).expect("fixture");
        let outcome = fixture.realtime.connect_once(PLAIN).await;
        assert_eq!(outcome, ConnectOutcome::InsecureBrokerRefused);
        assert!(fixture.realtime.recorded().is_empty());
    });
}

/// An `http` server may advertise either; only `https` with a plain broker is refused.
#[test]
fn an_http_server_connects_plain_or_over_tls() {
    run!(async {
        let port = Arc::new(ScriptedPort::default());
        let auth = signed_in().expect("auth");
        let session = try_session("http://gatuno.lan", &auth, port).expect("session");
        let (realtime, _calls) =
            fixture_over(session, Some("http://gatuno.lan"), Vec::new()).expect("client");
        realtime.connect_once(PLAIN).await;
        realtime.connect_once(TLS).await;
        let sent = realtime.recorded();
        let asked: Vec<_> = sent.iter().map(|request| request.security).collect();
        assert_eq!(asked, [Security::Plain, Security::Tls]);
    });
}

/// The negative test of the origin rule: tokens another host issued never leave.
#[test]
fn the_token_of_another_host_is_never_sent() {
    run!(async {
        let port = Arc::new(ScriptedPort::default());
        let auth = signed_in().expect("auth");
        let session = try_session("https://other.example", &auth, port).expect("session");
        let (realtime, _calls) = fixture_over(session, Some(SERVER), Vec::new()).expect("client");
        assert_eq!(realtime.connect_once(TLS).await, ConnectOutcome::NoSession);
        assert!(realtime.recorded().is_empty());
    });
}

/// The same host on another scheme or port is another origin to the session.
#[test]
fn the_token_of_another_origin_of_the_host_is_never_sent() {
    run!(async {
        let port = Arc::new(ScriptedPort::default());
        let auth = signed_in().expect("auth");
        let session = try_session("http://gatuno.example", &auth, port).expect("session");
        let (realtime, _calls) = fixture_over(session, Some(SERVER), Vec::new()).expect("client");
        assert_eq!(realtime.connect_once(TLS).await, ConnectOutcome::NoSession);
        assert!(realtime.recorded().is_empty());
    });
}

#[test]
fn a_signed_out_session_makes_no_attempt() {
    run!(async {
        let port = Arc::new(ScriptedPort::default());
        let session = try_session(SERVER, &TestAuth::SignedOut, port).expect("session");
        let (realtime, _calls) = fixture_over(session, Some(SERVER), Vec::new()).expect("client");
        assert_eq!(realtime.connect_once(TLS).await, ConnectOutcome::NoSession);
        assert!(realtime.recorded().is_empty());
    });
}

#[test]
fn without_a_server_no_attempt_is_made_until_one_is_set() {
    run!(async {
        let port = Arc::new(ScriptedPort::default());
        let auth = signed_in().expect("auth");
        let session = try_session(SERVER, &auth, port).expect("session");
        let (realtime, _calls) = fixture_over(session, None, Vec::new()).expect("client");
        assert_eq!(realtime.connect_once(TLS).await, ConnectOutcome::NoSession);
        assert!(realtime.recorded().is_empty());

        let address = ServerAddress::new(SERVER).expect("address");
        assert_eq!(realtime.set_server(address.clone()), Ok(()));
        assert_eq!(realtime.set_server(address.clone()), Err(ServerAlreadySet));
        assert_eq!(realtime.server(), Some(&address));
        realtime.connect_once(TLS).await;
        assert_eq!(realtime.recorded().len(), 1);
    });
}

/// Building the client, a lost connection and a failure start nothing: only a connect call
/// reaches the connect function.
#[test]
fn the_client_never_connects_on_its_own() {
    run!(async {
        let (link, remote) = Link::scripted();
        let fixture = fixture(vec![ready(Ok(link))]).expect("fixture");
        assert!(fixture.realtime.recorded().is_empty());

        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::Connected
        );
        let mut remote = remote;
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        drop(remote);
        assert_eq!(soon(stream.next()).await.expect("in time"), None);
        assert_eq!(fixture.realtime.recorded().len(), 1);
    });
}

#[test]
fn a_connect_while_connected_starts_no_second_connection() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::Connected
        );
        assert_eq!(fixture.realtime.recorded().len(), 1);
        assert_eq!(remote.state(), LinkState::Open);
    });
}

#[test]
fn two_connects_at_once_make_one_connection() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let (reply, release) = held(Ok(link));
        let mut fixture = fixture(vec![reply]).expect("fixture");
        let (first, second) = (Arc::clone(&fixture.realtime), Arc::clone(&fixture.realtime));
        let first = tokio::spawn(connecting(first));
        soon(fixture.called.recv()).await.expect("first attempt");
        let second = tokio::spawn(connecting(second));
        release.send(()).expect("held");
        let outcomes = (first.await.expect("first"), second.await.expect("second"));
        assert_eq!(
            outcomes,
            (ConnectOutcome::Connected, ConnectOutcome::Connected)
        );
        assert_eq!(fixture.realtime.recorded().len(), 1);
        assert_eq!(remote.state(), LinkState::Open);
    });
}

/// The broker rejected the token: the session refreshes it once, through its single-flight
/// entry, and the next attempt sends the new one.
#[test]
fn a_rejected_token_is_refreshed_and_not_sent_twice() {
    run!(async {
        let (link, _remote) = Link::scripted();
        let replies = vec![ready(Err(ConnectFailure::Rejected)), ready(Ok(link))];
        let fixture = fixture_refreshing(replies, vec![renewed()]).expect("fixture");
        let first = token_of(&fixture).expect("token");

        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::Rejected
        );
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::Connected
        );
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 1);
        let sent = passwords(&fixture.realtime);
        assert_eq!(sent, [first.expose(), RENEWED]);
    });
}

#[test]
fn a_rejection_stays_a_rejection_when_the_refresh_fails() {
    run!(async {
        let replies = vec![ready(Err(ConnectFailure::Rejected))];
        let fixture =
            fixture_refreshing(replies, vec![RefreshOutcome::Transient]).expect("fixture");
        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::Rejected
        );
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 1);
    });
}

/// Only a rejection says anything about the token.
#[test]
fn no_other_failure_refreshes_the_token() {
    run!(async {
        let failures = [
            ConnectFailure::ConnectionRefused,
            ConnectFailure::Tls,
            ConnectFailure::Network,
        ];
        let replies = failures.map(|failure| ready(Err(failure))).into();
        let fixture = fixture_refreshing(replies, vec![renewed()]).expect("fixture");
        attempts(&fixture.realtime, failures.len()).await;
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 0);
    });
}

#[test]
fn a_subscription_gives_the_decoded_messages_of_its_topic_in_order() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        remote.deliver(TOPIC, b"first");
        remote.deliver("users/someone-else/reading-progress", b"foreign");
        remote.deliver(TOPIC, b"second");
        let first = soon(stream.next()).await.expect("in time");
        let second = soon(stream.next()).await.expect("in time");
        assert_eq!(first.as_deref(), Some("first"));
        assert_eq!(second.as_deref(), Some("second"));
    });
}

#[test]
fn a_payload_the_decode_function_rejects_is_dropped_and_the_stream_stays_open() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        remote.deliver(TOPIC, &[0xff, 0xfe]);
        remote.deliver(TOPIC, b"readable");
        let next = soon(stream.next()).await.expect("in time");
        assert_eq!(next.as_deref(), Some("readable"));
    });
}

#[test]
fn a_subscription_the_broker_refuses_is_a_typed_error() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let (stream, refused) = tokio::join!(
            fixture.realtime.subscribe(TOPIC, text),
            remote.refuse_next()
        );
        assert_eq!(refused.as_deref(), Some(TOPIC));
        assert_eq!(stream.err(), Some(SubscribeError::Refused));
    });
}

#[test]
fn a_subscription_needs_a_connection_and_a_topic_name() {
    run!(async {
        let fixture = fixture(Vec::new()).expect("fixture");
        let unconnected = fixture.realtime.subscribe(TOPIC, text).await;
        assert_eq!(unconnected.err(), Some(SubscribeError::NotConnected));

        let (fixture, _remote) = connected().await.expect("connected");
        let filters = ["", "users/+/reading-progress", "users/#", "users/\0"];
        let refused = refusals(&fixture.realtime, &filters).await;
        assert_eq!(refused, [Some(SubscribeError::InvalidTopic); 4]);
    });
}

#[test]
fn a_connection_lost_before_the_broker_answers_is_a_typed_error() {
    run!(async {
        let (fixture, remote) = connected().await.expect("connected");
        let pending = fixture.realtime.subscribe(TOPIC, text);
        let lost = lose(remote);
        let (stream, ()) = tokio::join!(pending, lost);
        assert_eq!(stream.err(), Some(SubscribeError::ConnectionLost));
    });
}

/// The first stream ends only when the broker grants the second subscription.
#[test]
fn a_refused_second_subscription_leaves_the_first_stream_open() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut first = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("first");
        let (second, refused) = tokio::join!(
            fixture.realtime.subscribe(TOPIC, text),
            remote.refuse_next()
        );
        remote.deliver(TOPIC, b"still here");
        let next = soon(first.next()).await.expect("in time");
        assert_eq!(refused.as_deref(), Some(TOPIC));
        assert_eq!(second.err(), Some(SubscribeError::Refused));
        assert_eq!(next.as_deref(), Some("still here"));
    });
}

#[test]
fn a_second_subscription_to_a_topic_ends_the_stream_of_the_first() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut first = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("first");
        let mut second = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("second");
        remote.deliver(TOPIC, b"once");
        assert_eq!(soon(first.next()).await.expect("in time"), None);
        let next = soon(second.next()).await.expect("in time");
        assert_eq!(next.as_deref(), Some("once"));
    });
}

#[test]
fn disconnect_ends_the_streams_and_hangs_up() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        fixture.realtime.disconnect();
        remote.deliver(TOPIC, b"late");
        assert_eq!(soon(stream.next()).await.expect("in time"), None);
        soon(remote.hung_up()).await.expect("hung up");
        let after = fixture.realtime.subscribe(TOPIC, text).await;
        assert_eq!(after.err(), Some(SubscribeError::NotConnected));
        assert_eq!(fixture.realtime.recorded().len(), 1);
    });
}

/// The connect function has not answered: the attempt is dropped where it stands, so nothing
/// more of it is sent, and nothing is refreshed.
#[test]
fn a_disconnect_during_an_attempt_drops_it() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let (reply, _release, dropped) = held_counting(Ok(link));
        let mut fixture = fixture_refreshing(vec![reply], vec![renewed()]).expect("fixture");
        let client = Arc::clone(&fixture.realtime);
        let attempt = tokio::spawn(connecting(client));
        soon(fixture.called.recv()).await.expect("attempt started");
        fixture.realtime.disconnect();
        let outcome = soon(attempt).await.expect("in time").expect("attempt");
        assert_eq!(outcome, ConnectOutcome::Disconnected);
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 0);
        soon(remote.hung_up()).await.expect("hung up");
        let after = fixture.realtime.subscribe(TOPIC, text).await;
        assert_eq!(after.err(), Some(SubscribeError::NotConnected));
    });
}

/// The rejection and the disconnect arrive together: the call answers the disconnect, and the
/// token is not refreshed for an attempt nobody wants.
#[test]
fn a_disconnect_that_comes_with_a_rejection_refreshes_nothing() {
    run!(async {
        let slot = Slot::<Arc<Realtime>>::default();
        let reply = acting(&slot, disconnect, Err(ConnectFailure::Rejected));
        let fixture = fixture_refreshing(vec![reply], vec![renewed()]).expect("fixture");
        slot.set(Arc::clone(&fixture.realtime)).expect("empty slot");
        let outcome = fixture.realtime.connect_once(TLS).await;
        assert_eq!(outcome, ConnectOutcome::Disconnected);
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 0);
    });
}

/// The session ended between the plan of the attempt and its rejection.
#[test]
fn a_rejection_for_an_ended_session_refreshes_nothing() {
    run!(async {
        let slot = Slot::<Arc<Session>>::default();
        let reply = acting(&slot, sign_out, Err(ConnectFailure::Rejected));
        let fixture = fixture_refreshing(vec![reply], vec![renewed()]).expect("fixture");
        slot.set(Arc::clone(&fixture.session)).expect("empty slot");
        let outcome = fixture.realtime.connect_once(TLS).await;
        assert_eq!(outcome, ConnectOutcome::NoSession);
        assert_eq!(fixture.port.calls.load(Ordering::SeqCst), 0);
    });
}

/// The connection captures (generation, user id) when it starts: a sign-out while the attempt
/// runs drops the attempt, with no disconnect call.
#[test]
fn a_sign_out_during_an_attempt_drops_it() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let (reply, _release, dropped) = held_counting(Ok(link));
        let mut fixture = fixture(vec![reply]).expect("fixture");
        let client = Arc::clone(&fixture.realtime);
        let attempt = tokio::spawn(connecting(client));
        soon(fixture.called.recv()).await.expect("attempt started");
        fixture.session.detach();
        let outcome = soon(attempt).await.expect("in time").expect("attempt");
        assert_eq!(outcome, ConnectOutcome::NoSession);
        assert_eq!(dropped.load(Ordering::SeqCst), 1);
        soon(remote.hung_up()).await.expect("hung up");
    });
}

/// The broker accepted, and the session ended in the same step: the connection belongs to
/// nobody.
#[test]
fn a_connection_made_for_an_older_generation_is_not_kept() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let slot = Slot::<Arc<Session>>::default();
        let fixture = fixture(vec![acting(&slot, sign_out, Ok(link))]).expect("fixture");
        slot.set(Arc::clone(&fixture.session)).expect("empty slot");
        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::NoSession
        );
        soon(remote.hung_up()).await.expect("hung up");
    });
}

/// No message arrives and nobody calls disconnect: the end of the session alone closes the
/// connection and ends its streams.
#[test]
fn a_sign_out_closes_a_quiet_connection() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        fixture.session.detach();
        assert_eq!(soon(stream.next()).await.expect("in time"), None);
        soon(remote.hung_up()).await.expect("hung up");
        let after = fixture.realtime.subscribe(TOPIC, text).await;
        assert_eq!(after.err(), Some(SubscribeError::NotConnected));
    });
}

#[test]
fn a_message_from_an_older_generation_is_dropped_with_its_connection() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        remote.deliver(TOPIC, b"before");
        let before = soon(stream.next()).await.expect("in time");
        fixture.session.detach();
        remote.deliver(TOPIC, b"after");
        let after = soon(stream.next()).await.expect("in time");
        assert_eq!((before.as_deref(), after), (Some("before"), None));
        soon(remote.hung_up()).await.expect("hung up");
    });
}

/// After a sign-out the connection of the previous user is not "a connection that is up": a
/// connect call drops it, and makes no attempt for nobody.
#[test]
fn a_connect_after_a_sign_out_drops_the_connection_of_the_older_generation() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        fixture.session.detach();
        let stale = fixture.realtime.subscribe(TOPIC, text).await;
        assert_eq!(stale.err(), Some(SubscribeError::NotConnected));
        assert_eq!(
            fixture.realtime.connect_once(TLS).await,
            ConnectOutcome::NoSession
        );
        soon(remote.hung_up()).await.expect("hung up");
        assert_eq!(fixture.realtime.recorded().len(), 1);
    });
}

#[test]
fn dropping_the_client_hangs_up() {
    run!(async {
        let (fixture, mut remote) = connected().await.expect("connected");
        let mut stream = subscribed(&fixture.realtime, &mut remote, TOPIC)
            .await
            .expect("subscription");
        drop(fixture);
        assert_eq!(soon(stream.next()).await.expect("in time"), None);
        soon(remote.hung_up()).await.expect("hung up");
    });
}

/// The request a connect function gets is a value: a test can build one, and no public item of
/// the crate takes it back without the `test-support` feature.
#[test]
fn a_connect_request_is_plain_data() {
    let request = ConnectRequest {
        host: "gatuno.example".to_owned(),
        port: 8884,
        security: Security::Tls,
        client_id: "client".to_owned(),
        username: "user".to_owned(),
        password: Token::new("secret-token"),
    };
    assert!(!format!("{request:?}").contains("secret-token"));
}
