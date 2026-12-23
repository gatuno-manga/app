//! The live-sync status, the connect timeout and the reconnect (#597), on the paused-time runner
//! with the scripted connect function (#591, #378). No socket is opened and no test waits for
//! a real second: the clock jumps to the next timer.

use std::collections::VecDeque;
use std::error::Error;
use std::future::pending;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{ServerAddress, ServerOrigin, UserId};
use gatuno_realtime::{
    BACKOFF_CAP, BACKOFF_FIRST, Broker, Config, ConnectFailure, ConnectFuture, ConnectReply, Link,
    Realtime, Remote, STABLE_AFTER, Security, Status, Subscription, UNREACHABLE_AFTER_TIMEOUTS,
    backoff,
};
use gatuno_session::{
    Clock, RefreshOutcome, RefreshPort, RefreshedTokens, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use tokio::time::{Instant, sleep, timeout};

type Failure = Box<dyn Error>;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const TOPIC: &str = "users/123e4567-e89b-12d3-a456-426614174000/reading-progress";
const SERVER: &str = "https://gatuno.example";
const RENEWED: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMX0.renewed";
/// A guard against a hang, in the virtual time of the runner.
const GUARD: Duration = Duration::from_secs(36_000);
/// Far beyond the connect timeout and the backoff cap.
const LONG: Duration = Duration::from_mins(20);
/// The connect timeout is 15 s.
const JUST_BEFORE_TIMEOUT: Duration = Duration::from_millis(14_999);
const JUST_AFTER_TIMEOUT: Duration = Duration::from_millis(15_001);
const TLS: Broker = Broker::Advertised {
    port: 8884,
    security: Security::Tls,
};
const PLAIN: Broker = Broker::Advertised {
    port: 1883,
    security: Security::Plain,
};

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! run {
    ($future:expr) => {
        block_on_paused($future).expect("runtime")
    };
}

/// Waits for a status the test cannot do without.
macro_rules! reach {
    ($fixture:expr, $status:expr) => {
        $fixture
            .reaches($status)
            .await
            .expect("the status came in time")
    };
}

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

fn session_with(answers: Vec<RefreshOutcome>) -> Result<Arc<Session>, Failure> {
    let port = Arc::new(ScriptedPort {
        answers: Mutex::new(answers.into()),
        calls: AtomicUsize::new(0),
    });
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let wiring = TestWiring::new(ServerOrigin::new(SERVER)?, port, Arc::new(StoppedClock));
    let session = Session::with_refresh(Arc::new(FakeSecretStore::new()), &auth, wiring)?;
    Ok(Arc::new(session))
}

/// What the scripted connect function answers with, one per call.
enum Reply {
    Accept(Link),
    Fail(ConnectFailure),
    /// No answer, ever: the connect timeout ends it.
    Hang,
}

fn future_of(reply: Reply) -> ConnectFuture {
    match reply {
        Reply::Accept(link) => Box::pin(async move { Ok(link) }),
        Reply::Fail(failure) => Box::pin(async move { Err(failure) }),
        Reply::Hang => Box::pin(pending::<ConnectReply>()),
    }
}

/// A client over a scripted connect function, and the time of each call. Calls past the script
/// fail with a network error.
struct Fixture {
    realtime: Realtime,
    session: Arc<Session>,
    started: Instant,
    times: Arc<Mutex<Vec<Instant>>>,
}

fn fixture_in(session: Arc<Session>, replies: Vec<Reply>) -> Result<Fixture, Failure> {
    let queue = Mutex::new(VecDeque::from(replies));
    let times = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&times);
    let config = Config::new(
        Arc::clone(&session),
        Some(ServerAddress::new(SERVER)?),
        "device-1",
    );
    let realtime = Realtime::with_connector(config, move |_request| {
        seen.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Instant::now());
        let next = queue
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front();
        future_of(next.unwrap_or(Reply::Fail(ConnectFailure::Network)))
    });
    Ok(Fixture {
        realtime,
        session,
        started: Instant::now(),
        times,
    })
}

fn try_fixture(replies: Vec<Reply>) -> Result<Fixture, Failure> {
    fixture_in(session_with(Vec::new())?, replies)
}

/// A client of a signed-in session. A test unwraps it here, where `expect` is allowed.
macro_rules! fixture {
    ($replies:expr) => {
        try_fixture($replies).expect("fixture")
    };
}

impl Fixture {
    fn attempts(&self) -> usize {
        self.realtime.recorded().len()
    }

    /// The seconds from the start to each attempt.
    fn offsets(&self) -> Vec<u64> {
        let times = self.times.lock().unwrap_or_else(PoisonError::into_inner);
        times
            .iter()
            .map(|time| time.duration_since(self.started).as_secs())
            .collect()
    }

    fn status(&self) -> Status {
        *self.realtime.status().borrow()
    }

    async fn reaches(&self, status: Status) -> Result<(), Failure> {
        let mut watched = self.realtime.status();
        timeout(GUARD, watched.wait_for(|now| *now == status)).await??;
        Ok(())
    }

    /// Lets time pass far beyond every timeout and backoff, so a stray attempt would show.
    async fn long_after(&self) {
        sleep(LONG).await;
    }
}

fn text(payload: &[u8]) -> Option<String> {
    String::from_utf8(payload.to_vec()).ok()
}

async fn subscribed(
    realtime: &Realtime,
    remote: &mut Remote,
) -> Result<Subscription<String>, Failure> {
    let (stream, granted) = tokio::join!(realtime.subscribe(TOPIC, text), remote.grant_next());
    assert_eq!(granted.as_deref(), Some(TOPIC));
    Ok(stream?)
}

#[test]
fn the_status_is_idle_before_any_connect_and_a_late_subscriber_sees_the_current_value() {
    run!(async {
        let fixture = fixture!(vec![Reply::Fail(ConnectFailure::Rejected)]);
        assert_eq!(fixture.status(), Status::Idle);
        assert_eq!(fixture.attempts(), 0);

        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Rejected)
            .await
            .expect("the status came in time");
        assert_eq!(*fixture.realtime.status().borrow(), Status::Rejected);
    });
}

#[test]
fn connecting_then_live_when_the_broker_accepts() {
    run!(async {
        let (link, _remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(link)]);
        fixture.realtime.connect(TLS);
        assert_eq!(fixture.status(), Status::Connecting);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 1);
    });
}

#[test]
fn no_broker_is_reported_without_an_attempt() {
    run!(async {
        let fixture = fixture!(Vec::new());
        fixture.realtime.connect(Broker::None);
        assert_eq!(fixture.status(), Status::NoBroker);
        fixture.long_after().await;
        assert_eq!(fixture.attempts(), 0);
    });
}

#[test]
fn an_https_server_with_a_plain_broker_is_reported_without_an_attempt() {
    run!(async {
        let fixture = fixture!(Vec::new());
        fixture.realtime.connect(PLAIN);
        assert_eq!(fixture.status(), Status::InsecureBrokerRefused);
        fixture.long_after().await;
        assert_eq!(fixture.attempts(), 0);
    });
}

#[test]
fn a_connection_refused_status_makes_no_further_attempt() {
    run!(async {
        let fixture = fixture!(vec![Reply::Fail(ConnectFailure::ConnectionRefused)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::ConnectionRefused)
            .await
            .expect("the status came in time");
        fixture.long_after().await;
        assert_eq!(
            (fixture.attempts(), fixture.status()),
            (1, Status::ConnectionRefused)
        );
    });
}

#[test]
fn a_tls_failure_makes_no_further_attempt() {
    run!(async {
        let fixture = fixture!(vec![Reply::Fail(ConnectFailure::Tls)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::TlsFailed)
            .await
            .expect("the status came in time");
        fixture.long_after().await;
        assert_eq!(
            (fixture.attempts(), fixture.status()),
            (1, Status::TlsFailed)
        );
    });
}

#[test]
fn a_rejection_makes_no_further_attempt() {
    run!(async {
        let fixture = fixture!(vec![Reply::Fail(ConnectFailure::Rejected)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Rejected)
            .await
            .expect("the status came in time");
        fixture.long_after().await;
        assert_eq!(
            (fixture.attempts(), fixture.status()),
            (1, Status::Rejected)
        );
    });
}

#[test]
fn an_attempt_with_no_answer_is_ended_at_the_connect_timeout_and_retried() {
    run!(async {
        let fixture = fixture!(vec![Reply::Hang]);
        fixture.realtime.connect(TLS);
        sleep(JUST_BEFORE_TIMEOUT).await;
        assert_eq!(fixture.attempts(), 1);
        sleep(Duration::from_millis(2)).await;
        assert_eq!(fixture.status(), Status::Connecting);
        // The second attempt starts after the first delay.
        sleep(BACKOFF_FIRST).await;
        assert_eq!(fixture.attempts(), 2);
    });
}

/// 15 s, 1 s, 15 s, 2 s, 15 s: the third timeout, and not the first or the second.
/// Every status the watch shows up to and including `last`.
async fn statuses_until(realtime: &Realtime, last: Status) -> Vec<Status> {
    let mut watched = realtime.status();
    let mut seen = vec![*watched.borrow_and_update()];
    while seen.last() != Some(&last) {
        let changed = timeout(GUARD, watched.changed()).await;
        assert!(matches!(changed, Ok(Ok(()))), "the status changed in time");
        seen.push(*watched.borrow_and_update());
    }
    seen
}

#[test]
fn the_third_consecutive_timeout_is_broker_unreachable() {
    run!(async {
        let fixture = fixture!(vec![Reply::Hang, Reply::Hang, Reply::Hang, Reply::Hang]);
        fixture.realtime.connect(TLS);
        let seen = statuses_until(&fixture.realtime, Status::BrokerUnreachable).await;
        assert_eq!(UNREACHABLE_AFTER_TIMEOUTS, 3);
        assert_eq!(fixture.started.elapsed().as_secs(), 48);
        assert_eq!(fixture.attempts(), 3);
        assert_eq!(fixture.offsets(), [0, 16, 33]);
        // "Connecting" held through the first and the second timeout.
        assert_eq!(seen, [Status::Connecting, Status::BrokerUnreachable]);
    });
}

#[test]
fn after_broker_unreachable_the_crate_stops_until_the_next_connect_call() {
    run!(async {
        let fixture = fixture!(vec![Reply::Hang, Reply::Hang, Reply::Hang]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::BrokerUnreachable)
            .await
            .expect("the status came in time");
        fixture.long_after().await;
        assert_eq!(
            (fixture.attempts(), fixture.status()),
            (3, Status::BrokerUnreachable)
        );
    });
}

#[test]
fn a_new_connect_call_resets_the_timeout_count() {
    run!(async {
        let fixture = fixture!(hangs(6));
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::BrokerUnreachable)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 3);

        fixture.realtime.connect(TLS);
        assert_eq!(fixture.status(), Status::Connecting);
        // One timeout is not "unreachable" again.
        sleep(JUST_AFTER_TIMEOUT).await;
        assert_eq!(
            (fixture.attempts(), fixture.status()),
            (4, Status::Connecting)
        );
        fixture
            .reaches(Status::BrokerUnreachable)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 6);
    });
}

fn hangs(count: usize) -> Vec<Reply> {
    (0..count).map(|_| Reply::Hang).collect()
}

#[test]
fn a_successful_connect_resets_the_timeout_count() {
    run!(async {
        let (first, remote) = Link::scripted();
        let (second, _remote) = Link::scripted();
        let mut replies = vec![Reply::Hang, Reply::Hang, Reply::Accept(first)];
        replies.extend(hangs(2));
        replies.push(Reply::Accept(second));
        let fixture = fixture!(replies);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        drop(remote);
        fixture
            .reaches(Status::Connecting)
            .await
            .expect("the status came in time");
        // Two more timeouts are fewer than three in a row: the count started again.
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 6);
    });
}

#[test]
fn a_network_error_is_retried_with_the_backoff_up_to_its_cap() {
    run!(async {
        let fixture = fixture!(Vec::new());
        fixture.realtime.connect(TLS);
        // Attempts at 0 s, then after 1, 2, 4, 8, 16, 32, 60 and 60 s.
        sleep(Duration::from_secs(184)).await;
        assert_eq!(fixture.offsets(), [0, 1, 3, 7, 15, 31, 63, 123, 183]);
        assert_eq!(fixture.status(), Status::Connecting);
        assert_eq!(backoff(6), BACKOFF_CAP);
    });
}

#[test]
fn a_lost_connection_is_retried_and_the_status_is_connecting_meanwhile() {
    run!(async {
        let (first, remote) = Link::scripted();
        let (second, _remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(first), Reply::Accept(second)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        drop(remote);
        fixture
            .reaches(Status::Connecting)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 1);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 2);
    });
}

#[test]
fn a_reconnect_subscribes_again_to_the_topics_of_the_lost_connection() {
    run!(async {
        let (first, mut remote) = Link::scripted();
        let (second, mut again) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(first), Reply::Accept(second)]);
        fixture.realtime.connect(TLS);
        reach!(fixture, Status::Live);
        let mut stream = subscribed(&fixture.realtime, &mut remote)
            .await
            .expect("subscription");
        remote.deliver(TOPIC, b"before");
        assert_eq!(stream.next().await.as_deref(), Some("before"));
        drop(remote);

        // The stream stays open, and the status is "live" only once the topic is back.
        reach!(fixture, Status::Connecting);
        assert_eq!(again.grant_next().await.as_deref(), Some(TOPIC));
        reach!(fixture, Status::Live);
        again.deliver(TOPIC, b"after");
        assert_eq!(stream.next().await.as_deref(), Some("after"));
    });
}

#[test]
fn connect_from_connecting_and_from_live_starts_no_second_connection() {
    run!(async {
        let (link, _remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Hang, Reply::Accept(link)]);
        fixture.realtime.connect(TLS);
        fixture.realtime.connect(TLS);
        sleep(Duration::from_millis(10)).await;
        assert_eq!(fixture.attempts(), 1);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        fixture.realtime.connect(TLS);
        fixture.long_after().await;
        assert_eq!((fixture.attempts(), fixture.status()), (2, Status::Live));
    });
}

async fn connect_until(fixture: &Fixture, status: Status) -> Result<(), Failure> {
    fixture.realtime.connect(TLS);
    fixture.reaches(status).await
}

#[test]
fn connect_from_each_terminal_status_starts_a_fresh_attempt() {
    run!(async {
        let (link, _remote) = Link::scripted();
        let fixture = fixture!(vec![
            Reply::Fail(ConnectFailure::ConnectionRefused),
            Reply::Fail(ConnectFailure::Tls),
            Reply::Fail(ConnectFailure::Rejected),
            Reply::Accept(link),
        ]);
        connect_until(&fixture, Status::ConnectionRefused)
            .await
            .expect("refused");
        connect_until(&fixture, Status::TlsFailed)
            .await
            .expect("tls");
        connect_until(&fixture, Status::Rejected)
            .await
            .expect("rejected");
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        assert_eq!(fixture.attempts(), 4);
    });
}

#[test]
fn connect_from_no_broker_with_the_fields_fetched_again_connects() {
    run!(async {
        let (link, _remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(link)]);
        fixture.realtime.connect(Broker::None);
        assert_eq!(fixture.status(), Status::NoBroker);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
    });
}

#[test]
fn every_attempt_takes_the_token_again_from_the_session() {
    run!(async {
        let renewed = RefreshOutcome::Renewed(RefreshedTokens {
            access: Token::new(RENEWED),
            refresh: Token::new("refresh-2"),
        });
        let session = session_with(vec![renewed]).expect("session");
        let fixture =
            fixture_in(session, vec![Reply::Fail(ConnectFailure::Rejected)]).expect("fixture");
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Rejected)
            .await
            .expect("the status came in time");
        fixture.realtime.connect(TLS);
        sleep(Duration::from_millis(10)).await;
        let sent: Vec<String> = fixture
            .realtime
            .recorded()
            .iter()
            .map(|request| request.password.expose().to_owned())
            .collect();
        assert_eq!(sent.len(), 2);
        assert_ne!(sent.first(), sent.get(1));
        assert_eq!(sent.get(1).map(String::as_str), Some(RENEWED));
    });
}

#[test]
fn disconnect_moves_any_status_to_idle_and_cancels_a_pending_retry() {
    run!(async {
        let fixture = fixture!(Vec::new());
        fixture.realtime.connect(TLS);
        sleep(Duration::from_millis(100)).await;
        assert_eq!(
            (fixture.attempts(), fixture.status()),
            (1, Status::Connecting)
        );

        fixture.realtime.disconnect();
        assert_eq!(fixture.status(), Status::Idle);
        fixture.long_after().await;
        assert_eq!((fixture.attempts(), fixture.status()), (1, Status::Idle));
    });
}

#[test]
fn disconnect_from_live_and_from_a_terminal_status_is_idle() {
    run!(async {
        let (link, _remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(link)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        fixture.realtime.disconnect();
        assert_eq!(fixture.status(), Status::Idle);

        let refused = fixture!(vec![Reply::Fail(ConnectFailure::Tls)]);
        refused.realtime.connect(TLS);
        refused
            .reaches(Status::TlsFailed)
            .await
            .expect("the status came in time");
        refused.realtime.disconnect();
        assert_eq!(refused.status(), Status::Idle);
    });
}

#[test]
fn a_retry_of_an_older_generation_is_cancelled_after_a_sign_out() {
    run!(async {
        let fixture = fixture!(Vec::new());
        fixture.realtime.connect(TLS);
        sleep(Duration::from_millis(100)).await;
        assert_eq!(fixture.status(), Status::Connecting);

        fixture.session.detach();
        fixture.long_after().await;
        assert_eq!((fixture.attempts(), fixture.status()), (1, Status::Idle));
    });
}

#[test]
fn a_sign_out_while_live_is_idle_and_ends_the_stream() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(link)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        let mut stream = subscribed(&fixture.realtime, &mut remote)
            .await
            .expect("subscription");
        fixture.session.detach();
        assert_eq!(stream.next().await, None);
        fixture
            .reaches(Status::Idle)
            .await
            .expect("the status came in time");
        fixture.long_after().await;
        assert_eq!(fixture.attempts(), 1);
    });
}

#[test]
fn a_message_on_a_topic_nobody_subscribed_to_never_reaches_the_stream() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(link)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        let mut stream = subscribed(&fixture.realtime, &mut remote)
            .await
            .expect("subscription");
        remote.deliver("users/someone-else/reading-progress", b"foreign");
        remote.deliver(TOPIC, b"mine");
        assert_eq!(stream.next().await.as_deref(), Some("mine"));
    });
}

#[test]
fn a_payload_the_decode_function_rejects_leaves_the_stream_and_the_connection_up() {
    run!(async {
        let (link, mut remote) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(link)]);
        fixture.realtime.connect(TLS);
        fixture
            .reaches(Status::Live)
            .await
            .expect("the status came in time");
        let mut stream = subscribed(&fixture.realtime, &mut remote)
            .await
            .expect("subscription");
        remote.deliver(TOPIC, &[0xff, 0xfe]);
        remote.deliver(TOPIC, b"fine");
        assert_eq!(stream.next().await.as_deref(), Some("fine"));
        assert_eq!(fixture.status(), Status::Live);
    });
}

/// Every connection of the script is dropped by its broker as soon as it is accepted.
fn dropped_at_once(count: usize) -> Vec<Reply> {
    (0..count)
        .map(|_| {
            let (link, remote) = Link::scripted();
            drop(remote);
            Reply::Accept(link)
        })
        .collect()
}

#[test]
fn a_broker_that_accepts_and_drops_at_once_is_retried_with_a_growing_delay() {
    run!(async {
        let fixture = fixture!(dropped_at_once(8));
        fixture.realtime.connect(TLS);
        // Attempts at 0 s, then after 1, 2, 4, 8 and 16 s, not every second.
        sleep(Duration::from_secs(32)).await;
        assert_eq!(fixture.offsets(), [0, 1, 3, 7, 15, 31]);
        assert_eq!(fixture.status(), Status::Connecting);
    });
}

#[test]
fn a_connection_that_stayed_up_is_retried_from_the_first_delay() {
    run!(async {
        let (first, remote) = Link::scripted();
        let (second, _remote) = Link::scripted();
        let mut replies = dropped_at_once(2);
        replies.extend([Reply::Accept(first), Reply::Accept(second)]);
        let fixture = fixture!(replies);
        fixture.realtime.connect(TLS);
        // Two quick losses (0 s, 1 s), then the third attempt at 3 s is accepted and holds.
        sleep(Duration::from_secs(4)).await;
        assert_eq!(fixture.offsets(), [0, 1, 3]);
        assert_eq!(fixture.status(), Status::Live);
        sleep(STABLE_AFTER).await;
        drop(remote);
        reach!(fixture, Status::Connecting);
        sleep(BACKOFF_FIRST + Duration::from_millis(1)).await;
        // The step was reset: one second after the loss, not the four of the carried step.
        assert_eq!(fixture.offsets().len(), 4);
        assert_eq!(fixture.status(), Status::Live);
    });
}

#[test]
fn a_topic_the_broker_refuses_on_reconnect_ends_its_stream_and_the_others_go_on() {
    run!(async {
        let (first, mut remote) = Link::scripted();
        let (second, mut again) = Link::scripted();
        let fixture = fixture!(vec![Reply::Accept(first), Reply::Accept(second)]);
        fixture.realtime.connect(TLS);
        reach!(fixture, Status::Live);
        let mut stream = subscribed(&fixture.realtime, &mut remote)
            .await
            .expect("subscription");
        drop(remote);
        assert_eq!(again.refuse_next().await.as_deref(), Some(TOPIC));
        reach!(fixture, Status::Live);
        assert_eq!(stream.next().await, None);
        assert_eq!(fixture.attempts(), 2);
    });
}

#[test]
fn a_resubscribe_that_fails_closes_the_connection_and_retries() {
    run!(async {
        let (first, mut remote) = Link::scripted();
        let (second, again) = Link::scripted();
        let (third, mut last) = Link::scripted();
        let fixture = fixture!(vec![
            Reply::Accept(first),
            Reply::Accept(second),
            Reply::Accept(third),
        ]);
        fixture.realtime.connect(TLS);
        reach!(fixture, Status::Live);
        let mut stream = subscribed(&fixture.realtime, &mut remote)
            .await
            .expect("subscription");
        // The second connection ends before it answers the subscription.
        drop(again);
        drop(remote);
        assert_eq!(last.grant_next().await.as_deref(), Some(TOPIC));
        reach!(fixture, Status::Live);
        assert_eq!(fixture.attempts(), 3);
        last.deliver(TOPIC, b"back");
        assert_eq!(stream.next().await.as_deref(), Some("back"));
    });
}
