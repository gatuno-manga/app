//! The scheduled refresh and its entries (#561) on the paused runner, over a scripted refresh
//! port and a clock that follows the runtime's.

use std::collections::VecDeque;
use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_core::{ServerOrigin, UserId};
use gatuno_session::{
    AuthState, Clock, Credentials, Owner, RefreshError, RefreshOutcome, RefreshPort,
    RefreshedTokens, Session, SessionWiring, TestAuth, TestWiring, Token,
};
use gatuno_testkit::time::{Instant, sleep};
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use tokio::runtime::Handle;
use tokio::sync::Notify;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";

/// The wall clock at the start of a test, in seconds.
const EPOCH: u64 = 1_000_000;

#[derive(Debug)]
struct RuntimeClock(Instant);

impl Clock for RuntimeClock {
    fn now_secs(&self) -> u64 {
        EPOCH.saturating_add(self.0.elapsed().as_secs())
    }
}

/// An access token for `USER` that expires `secs` after the start.
fn access(secs: u64) -> Token {
    let payload =
        serde_json::json!({ "sub": USER, "roles": [], "exp": EPOCH.saturating_add(secs) });
    Token::new(format!(
        "h.{}.s",
        URL_SAFE_NO_PAD.encode(payload.to_string())
    ))
}

fn renewed(expires_after: u64) -> RefreshOutcome {
    RefreshOutcome::Renewed(RefreshedTokens {
        access: access(expires_after),
        refresh: Token::new("rotated"),
    })
}

/// Answers from a script, then transiently, and records when each call started. With a gate,
/// the first call waits to be released.
#[derive(Debug)]
struct ScriptedPort {
    start: Instant,
    answers: Mutex<VecDeque<RefreshOutcome>>,
    calls: Mutex<Vec<u64>>,
    release: Option<Arc<Notify>>,
}

#[async_trait::async_trait]
impl RefreshPort for ScriptedPort {
    async fn refresh(&self, _origin: &ServerOrigin, _refresh_token: &Token) -> RefreshOutcome {
        let first = {
            let mut calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
            calls.push(self.start.elapsed().as_secs());
            calls.len() == 1
        };
        if let Some(release) = self.release.as_ref().filter(|_| first) {
            release.notified().await;
        }
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.pop_front().unwrap_or(RefreshOutcome::Transient)
    }
}

impl ScriptedPort {
    /// The seconds after the start at which each call began.
    fn calls(&self) -> Vec<u64> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct World {
    session: Session,
    port: Arc<ScriptedPort>,
    store: Arc<FakeSecretStore>,
}

fn port(answers: Vec<RefreshOutcome>, release: Option<Arc<Notify>>) -> Arc<ScriptedPort> {
    Arc::new(ScriptedPort {
        start: Instant::now(),
        answers: Mutex::new(answers.into()),
        calls: Mutex::default(),
        release,
    })
}

fn origin() -> Result<ServerOrigin, Box<dyn Error>> {
    Ok(ServerOrigin::new("https://gatuno.example")?)
}

fn over(auth: &TestAuth, port: Arc<ScriptedPort>) -> Result<World, Box<dyn Error>> {
    let store = Arc::new(FakeSecretStore::new());
    let clock = Arc::new(RuntimeClock(port.start));
    let wiring =
        TestWiring::new(origin()?, port.clone(), clock).scheduled_on(&Handle::try_current()?);
    let session = Session::with_refresh(store.clone(), auth, wiring)?;
    Ok(World {
        session,
        port,
        store,
    })
}

fn signed_in(expires_after: u64) -> Result<TestAuth, Box<dyn Error>> {
    Ok(TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: vec![],
        expires_at: EPOCH.saturating_add(expires_after),
    })
}

/// A session whose token expires `expires_after` seconds from now.
fn world(expires_after: u64, answers: Vec<RefreshOutcome>) -> Result<World, Box<dyn Error>> {
    over(&signed_in(expires_after)?, port(answers, None))
}

impl World {
    fn sign_in(&self, expires_after: u64) -> Result<(), Box<dyn Error>> {
        let held = Credentials::new(origin()?, access(expires_after), Token::new("refresh"));
        Ok(self.session.store_sign_in(held)?)
    }
}

/// Sleeps until `secs` after the start of the port's world.
async fn until(world: &World, secs: u64) {
    let deadline = Duration::from_secs(secs);
    sleep(deadline.saturating_sub(world.port.start.elapsed())).await;
}

/// Lets the schedule task take what it was told.
async fn settle() {
    sleep(Duration::from_millis(1)).await;
}

fn run<T>(scenario: impl Future<Output = Result<T, Box<dyn Error>>>) -> Result<T, Box<dyn Error>> {
    block_on_paused(scenario)?
}

#[test]
fn the_token_is_refreshed_1_minute_before_expiry_and_again_for_the_new_one() {
    // AUTH-C13.
    let (before, after) = run(async {
        let world = world(600, vec![renewed(1_200)])?;
        until(&world, 539).await;
        let before = world.port.calls();
        until(&world, 1_141).await;
        Ok((before, world.port.calls()))
    })
    .expect("scenario");
    assert!(before.is_empty());
    assert_eq!(after, [540, 1_140]);
}

#[test]
fn a_failed_refresh_backs_off_from_30_s_doubling_up_to_5_min() {
    // AUTH-C13.
    let calls = run(async {
        let world = world(600, vec![])?;
        until(&world, 1_751).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [540, 570, 630, 750, 990, 1_290, 1_590]);
}

#[test]
fn new_tokens_reset_the_backoff() {
    let calls = run(async {
        let world = world(60, vec![])?;
        until(&world, 100).await;
        world.sign_in(200)?;
        until(&world, 215).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [0, 30, 90, 140, 170]);
}

#[test]
fn a_refresh_the_store_refuses_is_retried_with_backoff() {
    let calls = run(async {
        let world = world(600, vec![renewed(10_000), renewed(10_000)])?;
        world.store.fail_next_writes(Owner::Session, 1);
        until(&world, 700).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [540, 570]);
}

#[test]
fn tokens_born_near_expiry_are_refreshed_at_most_every_30_s() {
    let calls = run(async {
        let answers = vec![renewed(50), renewed(80), renewed(100)];
        let world = world(10, answers)?;
        until(&world, 61).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [0, 30, 60]);
}

#[test]
fn pause_stops_the_schedule_and_resume_inside_the_window_refreshes_at_once() {
    // AUTH-C14.
    let (paused, resumed) = run(async {
        let world = world(600, vec![renewed(10_000)])?;
        world.session.pause_refresh();
        world.session.pause_refresh();
        until(&world, 550).await;
        let paused = world.port.calls();
        world.session.resume_refresh();
        world.session.resume_refresh();
        settle().await;
        Ok((paused, world.port.calls()))
    })
    .expect("scenario");
    assert!(paused.is_empty());
    assert_eq!(resumed, [550]);
}

#[test]
fn resume_outside_the_window_keeps_the_schedule() {
    // AUTH-C14.
    let (resumed, later) = run(async {
        let world = world(600, vec![renewed(10_000)])?;
        world.session.pause_refresh();
        until(&world, 500).await;
        world.session.resume_refresh();
        settle().await;
        let resumed = world.port.calls();
        until(&world, 541).await;
        Ok((resumed, world.port.calls()))
    })
    .expect("scenario");
    assert!(resumed.is_empty());
    assert_eq!(later, [540]);
}

#[test]
fn pause_resets_the_backoff() {
    let calls = run(async {
        let world = world(60, vec![])?;
        until(&world, 100).await;
        world.session.pause_refresh();
        settle().await;
        world.session.resume_refresh();
        until(&world, 135).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [0, 30, 90, 100, 130]);
}

#[test]
fn reachable_again_refreshes_an_expired_token_at_once() {
    // AUTH-C20: in backoff, with the token expired since 60 s.
    let calls = run(async {
        let world = world(60, vec![])?;
        until(&world, 100).await;
        world.session.server_reachable_again();
        settle().await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [0, 30, 90, 100]);
}

#[test]
fn reachable_again_while_paused_refreshes_once_and_starts_no_backoff() {
    // AUTH-C20: the process started in the background with an expired token.
    let calls = run(async {
        let world = over(&TestAuth::SignedOut, port(vec![], None))?;
        world.session.pause_refresh();
        world.sign_in(10)?;
        until(&world, 100).await;
        world.session.server_reachable_again();
        until(&world, 1_000).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [100]);
}

#[test]
fn reachable_again_does_nothing_for_a_valid_token() {
    // AUTH-C20, also for a token inside the 1 minute window.
    let calls = run(async {
        let world = world(600, vec![])?;
        world.session.pause_refresh();
        until(&world, 560).await;
        world.session.server_reachable_again();
        until(&world, 1_000).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert!(calls.is_empty());
}

#[test]
fn a_refused_refresh_stops_the_schedule_and_the_entries_until_new_tokens() {
    let (refused, after) = run(async {
        let world = world(60, vec![RefreshOutcome::Refused])?;
        until(&world, 100).await;
        world.session.server_reachable_again();
        world.session.pause_refresh();
        settle().await;
        world.session.resume_refresh();
        until(&world, 1_000).await;
        let refused = world.port.calls();
        world.sign_in(1_100)?;
        until(&world, 1_041).await;
        Ok((refused, world.port.calls()))
    })
    .expect("scenario");
    assert_eq!(refused, [0]);
    assert_eq!(after, [0, 1_040]);
}

#[test]
fn a_refused_certificate_is_not_retried_on_a_timer_and_keeps_the_tokens() {
    let (calls, signed_in) = run(async {
        let world = world(600, vec![RefreshOutcome::Untrusted])?;
        until(&world, 1_751).await;
        Ok((world.port.calls(), world.session.session_ended().current()))
    })
    .expect("scenario");
    assert_eq!(calls, [540]);
    assert_eq!(signed_in, 0);
}

#[test]
fn a_refusal_of_a_direct_refresh_also_stops_the_timer() {
    let calls = run(async {
        let world = world(600, vec![RefreshOutcome::Refused])?;
        let refused = world.session.refresh().await;
        assert_eq!(refused, Err(RefreshError::SessionEnded));
        until(&world, 1_000).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [0]);
}

#[test]
fn dropping_the_session_ends_the_schedule() {
    let calls = run(async {
        let World { session, port, .. } = world(600, vec![])?;
        settle().await;
        drop(session);
        sleep(Duration::from_secs(1_000)).await;
        Ok(port.calls())
    })
    .expect("scenario");
    assert!(calls.is_empty());
}

async fn call_every_entry(world: &World) {
    for _ in 0..2 {
        world.session.pause_refresh();
        world.session.resume_refresh();
        world.session.server_reachable_again();
    }
    settle().await;
}

#[test]
fn signed_out_the_schedule_is_idle_and_every_entry_is_safe() {
    let calls = run(async {
        let world = world(600, vec![])?;
        world.session.detach();
        call_every_entry(&world).await;
        until(&world, 1_000).await;
        Ok(world.port.calls())
    })
    .expect("scenario");
    assert!(calls.is_empty());
}

#[test]
fn pause_does_not_abort_a_refresh_in_flight() {
    let (saved, calls) = run(async {
        let release = Arc::new(Notify::new());
        let port = port(vec![renewed(10_000)], Some(release.clone()));
        let world = over(&signed_in(60)?, port)?;
        settle().await;
        world.session.pause_refresh();
        settle().await;
        release.notify_one();
        until(&world, 100).await;
        let held = world.session.refresh_token_for(&origin()?);
        Ok((held, world.port.calls()))
    })
    .expect("scenario");
    assert_eq!(saved, Some(Token::new("rotated")));
    assert_eq!(calls, [0]);
}

#[test]
fn build_schedules_on_the_runtime_it_is_given() {
    let calls = run(async {
        let port = port(vec![], None);
        let store = Arc::new(FakeSecretStore::new());
        let wiring = SessionWiring {
            port: port.clone(),
            clock: Arc::new(RuntimeClock(port.start)),
        };
        let restored = Session::build(store, wiring, &Handle::try_current()?)?;
        restored.store_sign_in(Credentials::new(
            origin()?,
            access(100),
            Token::new("refresh"),
        ))?;
        sleep(Duration::from_secs(41)).await;
        Ok(port.calls())
    })
    .expect("scenario");
    assert_eq!(calls, [40]);
}

/// An expiry one hour before the start of a test: the token of a session left closed.
const LONG_AGO: u64 = EPOCH - 3_600;
/// An expiry 10 minutes after the start of a test.
const IN_10_MIN: u64 = EPOCH + 600;

/// A cold start: `Session::build` over a store that holds the tokens an earlier run saved. The
/// access token expires `expires_at` seconds since the Unix epoch. Nothing but `build` and its
/// schedule task touches the session.
fn restarted(expires_at: u64, answers: Vec<RefreshOutcome>) -> Result<World, Box<dyn Error>> {
    let store = Arc::new(FakeSecretStore::new());
    let earlier = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: vec![],
        expires_at,
    };
    drop(Session::with_auth_state(
        store.clone(),
        origin()?,
        &earlier,
    )?);
    let port = port(answers, None);
    let wiring = SessionWiring {
        port: port.clone(),
        clock: Arc::new(RuntimeClock(port.start)),
    };
    let session = Session::build(store.clone(), wiring, &Handle::try_current()?)?;
    Ok(World {
        session,
        port,
        store,
    })
}

impl World {
    fn signed_in(&self) -> bool {
        matches!(self.session.auth_state().current(), AuthState::SignedIn(_))
    }

    /// The refresh token a later cold start reads back from the store.
    fn stored_refresh(&self) -> Result<Option<Token>, Box<dyn Error>> {
        let later = Session::with_auth_state(self.store.clone(), origin()?, &TestAuth::SignedOut)?;
        Ok(later.refresh_token_for(&origin()?))
    }
}

#[test]
fn an_expired_token_is_refreshed_at_startup() {
    // AUTH-C12: restored already expired; the schedule task refreshes it, once.
    let (at_start, later, next, stored) = run(async {
        let world = restarted(LONG_AGO, vec![renewed(10_000)])?;
        settle().await;
        let at_start = world.port.calls();
        let stored = world.stored_refresh()?;
        until(&world, 9_939).await;
        let later = world.port.calls();
        until(&world, 9_941).await;
        Ok((at_start, later, world.port.calls(), stored))
    })
    .expect("scenario");
    assert_eq!(at_start, [0]);
    assert_eq!(stored, Some(Token::new("rotated")));
    assert_eq!(later, [0]);
    assert_eq!(next, [0, 9_940]);
}

#[test]
fn a_token_that_has_not_expired_is_not_refreshed_at_startup() {
    let (at_start, later) = run(async {
        let world = restarted(IN_10_MIN, vec![renewed(10_000)])?;
        settle().await;
        let at_start = world.port.calls();
        until(&world, 541).await;
        Ok((at_start, world.port.calls()))
    })
    .expect("scenario");
    assert!(at_start.is_empty());
    assert_eq!(later, [540]);
}

#[test]
fn a_refresh_refused_at_startup_ends_the_session_and_is_not_tried_again() {
    // AUTH-C12 with the policy of #560: the session reports it ended and keeps the tokens for
    // the sign-out flow of the app tier.
    let (ended, signed_in, stored, calls) = run(async {
        let world = restarted(LONG_AGO, vec![RefreshOutcome::Refused])?;
        settle().await;
        let ended = world.session.session_ended().current();
        call_every_entry(&world).await;
        until(&world, 1_000).await;
        Ok((
            ended,
            world.signed_in(),
            world.stored_refresh()?,
            world.port.calls(),
        ))
    })
    .expect("scenario");
    assert_eq!(ended, 1);
    assert!(signed_in);
    assert_eq!(stored, Some(Token::new("refresh")));
    assert_eq!(calls, [0]);
}

#[test]
fn a_network_failure_at_startup_keeps_the_stored_token_and_the_signed_in_state() {
    // AUTH-O2: restored already expired, the refresh fails for a reason that may pass.
    let (ended, signed_in, stored, calls) = run(async {
        let world = restarted(LONG_AGO, vec![])?;
        until(&world, 100).await;
        Ok((
            world.session.session_ended().current(),
            world.signed_in(),
            world.stored_refresh()?,
            world.port.calls(),
        ))
    })
    .expect("scenario");
    assert_eq!(ended, 0);
    assert!(signed_in);
    assert_eq!(stored, Some(Token::new("refresh")));
    assert_eq!(calls, [0, 30, 90]);
}

#[test]
fn a_start_in_the_background_refreshes_the_expired_token_on_resume() {
    // Paused before the task first ran. The wiring that pauses a process started in the
    // background is planned (#588); nothing orders it before the task, and a refresh already
    // in flight completes (`pause_does_not_abort_a_refresh_in_flight`).
    let (paused, resumed) = run(async {
        let world = restarted(LONG_AGO, vec![renewed(10_000)])?;
        world.session.pause_refresh();
        until(&world, 500).await;
        let paused = world.port.calls();
        world.session.resume_refresh();
        settle().await;
        Ok((paused, world.port.calls()))
    })
    .expect("scenario");
    assert!(paused.is_empty());
    assert_eq!(resumed, [500]);
}
