//! The single-flight refresh and its failure policy over a scripted refresh port (#560).

use std::collections::VecDeque;
use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{ServerOrigin, UserId};
use gatuno_session::{
    AuthState, Clock, Credentials, Owner, RefreshError, RefreshOutcome, RefreshPort,
    RefreshedTokens, SecretStoreError, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::{FakeSecretStore, block_on};
use tokio::sync::Notify;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
/// An unsigned token for `USER` with no roles.
const NEW_ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W119.sig";

/// Answers from a script and counts the calls. With a gate, each call waits to be released.
/// Whether a call waits to be released.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Gate {
    #[default]
    Open,
    Held,
}

#[derive(Debug, Default)]
struct ScriptedPort {
    answers: Mutex<VecDeque<RefreshOutcome>>,
    calls: AtomicUsize,
    entered: Notify,
    release: Notify,
    gate: Gate,
}

#[async_trait::async_trait]
impl RefreshPort for ScriptedPort {
    async fn refresh(&self, _origin: &ServerOrigin, _refresh_token: &Token) -> RefreshOutcome {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.gate == Gate::Held {
            self.entered.notify_one();
            self.release.notified().await;
        }
        let mut answers = self.answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.pop_front().unwrap_or(RefreshOutcome::Transient)
    }
}

impl ScriptedPort {
    fn new(answers: Vec<RefreshOutcome>, gate: Gate) -> Arc<Self> {
        Arc::new(Self {
            answers: Mutex::new(answers.into()),
            gate,
            ..Self::default()
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

#[derive(Debug)]
struct FixedClock(u64);

impl Clock for FixedClock {
    fn now_secs(&self) -> u64 {
        self.0
    }
}

fn renewed() -> RefreshOutcome {
    RefreshOutcome::Renewed(RefreshedTokens {
        access: Token::new(NEW_ACCESS),
        refresh: Token::new("rotated"),
    })
}

struct World {
    store: Arc<FakeSecretStore>,
    origin: ServerOrigin,
}

impl World {
    fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            store: Arc::new(FakeSecretStore::new()),
            origin: ServerOrigin::new("https://gatuno.example")?,
        })
    }

    fn session(
        &self,
        port: &Arc<ScriptedPort>,
        (expires_at, now): (u64, u64),
    ) -> Result<Session, Box<dyn Error>> {
        let auth = TestAuth::SignedIn {
            user_id: UserId::new(USER)?,
            roles: vec![],
            expires_at,
        };
        Ok(Session::with_refresh(
            self.store.clone(),
            &auth,
            self.wiring(port, now),
        )?)
    }

    fn wiring(&self, port: &Arc<ScriptedPort>, now: u64) -> TestWiring {
        TestWiring::new(self.origin.clone(), port.clone(), Arc::new(FixedClock(now)))
    }

    /// The refresh token a cold start reads back from the store.
    fn stored_refresh(&self) -> Result<Option<String>, Box<dyn Error>> {
        let restarted = Session::with_auth_state(
            self.store.clone(),
            self.origin.clone(),
            &TestAuth::SignedOut,
        )?;
        Ok(restarted
            .refresh_token_for(&self.origin)
            .map(|token| token.expose().to_owned()))
    }
}

/// Lets the port answer once a refresh reached it. Polled after the callers, so they have joined.
async fn release_when_entered(port: &ScriptedPort) {
    port.entered.notified().await;
    port.release.notify_one();
}

async fn two_callers(session: &Session, port: &ScriptedPort) -> [Result<(), RefreshError>; 2] {
    let (first, second, ()) = tokio::join!(
        session.refresh(),
        session.refresh(),
        release_when_entered(port)
    );
    [first, second]
}

async fn three_callers(session: &Session, port: &ScriptedPort) -> [Result<(), RefreshError>; 3] {
    let (first, second, third, ()) = tokio::join!(
        session.refresh(),
        session.refresh(),
        session.refresh(),
        release_when_entered(port)
    );
    [first, second, third]
}

/// Signs out once a refresh reached the port, then lets the port answer.
async fn sign_out_when_entered(session: &Session, port: &ScriptedPort) {
    port.entered.notified().await;
    assert!(session.detach().cleared().is_ok());
    port.release.notify_one();
}

fn signed_in(session: &Session) -> bool {
    matches!(session.auth_state().current(), AuthState::SignedIn(_))
}

#[test]
fn concurrent_callers_share_one_refresh_and_see_the_saved_tokens() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![renewed()], Gate::Held);
    let session = world.session(&port, (10, 0)).expect("setup");
    let results = block_on(three_callers(&session, &port)).expect("setup");
    assert_eq!(results, [Ok(()), Ok(()), Ok(())]);
    assert_eq!(port.calls(), 1);
    // Saved to the store, not only held in memory.
    assert_eq!(
        world.stored_refresh().expect("setup").as_deref(),
        Some("rotated")
    );
}

#[test]
fn a_refresh_after_the_flight_landed_is_a_new_flight() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![renewed(), renewed()], Gate::Open);
    let session = world.session(&port, (10, 0)).expect("setup");
    let results =
        block_on(async { [session.refresh().await, session.refresh().await] }).expect("setup");
    assert_eq!(results, [Ok(()), Ok(())]);
    assert_eq!(port.calls(), 2);
}

#[test]
fn a_refused_refresh_reports_session_ended_to_every_caller_and_does_not_sign_out() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![RefreshOutcome::Refused], Gate::Held);
    let session = world.session(&port, (10, 0)).expect("setup");
    let results = block_on(two_callers(&session, &port)).expect("setup");
    assert_eq!(results, [Err(RefreshError::SessionEnded); 2]);
    assert_eq!(port.calls(), 1);
    assert_eq!(session.session_ended().current(), 1);
    // The sign-out flow is the app tier's: this crate leaves the tokens for `detach`.
    assert!(signed_in(&session));
    assert_eq!(world.entries(), 1);
}

impl World {
    fn entries(&self) -> usize {
        self.store.entry_count(Owner::Session)
    }
}

#[test]
fn a_transient_failure_keeps_the_tokens_and_fails_every_caller_with_a_typed_error() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![RefreshOutcome::Transient], Gate::Held);
    let session = world.session(&port, (10, 0)).expect("setup");
    let results = block_on(two_callers(&session, &port)).expect("setup");
    assert_eq!(results, [Err(RefreshError::Transient); 2]);
    assert_eq!(session.session_ended().current(), 0);
    assert!(signed_in(&session));
    assert_eq!(
        world.stored_refresh().expect("setup").as_deref(),
        Some("refresh")
    );
}

#[test]
fn a_refused_certificate_keeps_the_tokens_and_fails_every_caller_as_untrusted() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![RefreshOutcome::Untrusted], Gate::Held);
    let session = world.session(&port, (10, 0)).expect("setup");
    let results = block_on(two_callers(&session, &port)).expect("setup");
    assert_eq!(results, [Err(RefreshError::Untrusted); 2]);
    assert_eq!(session.session_ended().current(), 0);
    assert!(signed_in(&session));
}

#[test]
fn a_refresh_with_no_session_fails_signed_out_without_calling_the_port() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![renewed()], Gate::Open);
    let session = Session::with_refresh(
        world.store.clone(),
        &TestAuth::SignedOut,
        world.wiring(&port, 0),
    )
    .expect("setup");
    assert_eq!(
        block_on(session.refresh()).expect("setup"),
        Err(RefreshError::SignedOut)
    );
    assert_eq!(port.calls(), 0);
}

#[test]
fn new_tokens_the_store_refuses_fail_the_callers_and_do_not_end_the_session() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![renewed()], Gate::Open);
    let session = world.session(&port, (10, 0)).expect("setup");
    world.store.fail_next_writes(Owner::Session, 1);
    let result = block_on(session.refresh()).expect("setup");
    assert_eq!(
        result,
        Err(RefreshError::Store(SecretStoreError::Transient))
    );
    assert_eq!(session.session_ended().current(), 0);
    assert!(signed_in(&session));
    // The store still holds the old tokens.
    assert_eq!(
        world.stored_refresh().expect("setup").as_deref(),
        Some("refresh")
    );
}

#[test]
fn a_result_that_arrives_after_a_sign_out_is_dropped() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![renewed()], Gate::Held);
    let session = world.session(&port, (10, 0)).expect("setup");
    let result = block_on(async {
        tokio::join!(session.refresh(), sign_out_when_entered(&session, &port)).0
    })
    .expect("setup");
    assert_eq!(result, Err(RefreshError::SignedOut));
    assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    assert!(session.access_token_for(&world.origin).is_none());
    assert_eq!(world.entries(), 0);
    assert_eq!(session.session_ended().current(), 0);
}

#[test]
fn a_refused_result_after_a_sign_out_does_not_report_session_ended() {
    let world = World::new().expect("setup");
    let port = ScriptedPort::new(vec![RefreshOutcome::Refused], Gate::Held);
    let session = world.session(&port, (10, 0)).expect("setup");
    let result = block_on(async {
        tokio::join!(session.refresh(), sign_out_when_entered(&session, &port)).0
    })
    .expect("setup");
    assert_eq!(result, Err(RefreshError::SignedOut));
    assert_eq!(session.session_ended().current(), 0);
}

/// An unsigned token for another user with no roles.
const OTHER_ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W119.sig";

/// The result of a refresh, the access token held after it, the refresh token stored after it and
/// how many times the session ended.
type Aftermath = (Result<(), RefreshError>, Option<Token>, Option<String>, u64);

/// Starts a refresh for `USER`, signs in with `access` while it is in flight, then lets the port
/// answer `outcome`.
async fn sign_in_during_a_refresh(
    access: &str,
    outcome: RefreshOutcome,
) -> Result<Aftermath, Box<dyn Error>> {
    let world = World::new()?;
    let port = ScriptedPort::new(vec![outcome], Gate::Held);
    let session = world.session(&port, (100, 0))?;
    let signing_in = async {
        port.entered.notified().await;
        let (access, refresh) = (Token::new(access), Token::new("of the sign-in"));
        let stored = session.store_sign_in(Credentials::new(world.origin.clone(), access, refresh));
        port.release.notify_one();
        stored
    };
    let (result, stored) = tokio::join!(session.refresh(), signing_in);
    stored?;
    let held = session.access_token_for(&world.origin);
    let ended = session.session_ended().current();
    Ok((result, held, world.stored_refresh()?, ended))
}

/// The tokens of the sign-in stand, in memory and in the store, and the session goes on.
fn assert_the_sign_in_stands(access: &str) {
    let stands = (
        Ok(()),
        Some(Token::new(access)),
        Some("of the sign-in".to_owned()),
        0,
    );
    for outcome in [renewed(), RefreshOutcome::Refused] {
        let seen = block_on(sign_in_during_a_refresh(access, outcome));
        assert_eq!(seen.ok().and_then(Result::ok).as_ref(), Some(&stands));
    }
}

#[test]
fn a_refresh_that_answers_after_another_user_signed_in_is_dropped() {
    assert_the_sign_in_stands(OTHER_ACCESS);
}

/// `renewed` issues the same access token; the refresh token tells the two apart.
#[test]
fn a_refresh_that_answers_after_the_same_user_signed_in_again_is_dropped() {
    assert_the_sign_in_stands(NEW_ACCESS);
}

#[test]
fn a_token_that_does_not_say_when_it_ends_is_never_at_its_end() {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let store = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(store, origin, &TestAuth::SignedOut).expect("session");
    // `NEW_ACCESS` has no `exp`; the other is no token of the api at all.
    for text in [NEW_ACCESS, "opaque"] {
        let token = Token::new(text);
        assert!(!session.is_at_its_end(&token, None), "{text}");
        assert!(!session.is_at_its_end(&token, Some(u64::MAX)), "{text}");
    }
}
