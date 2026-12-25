//! Where answers land: one at a time, on the session they were asked under.

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::RequestScope;
use gatuno_session::{
    AuthState, Credentials, SecretStoreError, Session, SessionError, SignInError, Token, Watch,
};

use crate::adapters::challenge::{Challenge, Claim, Pending};
use crate::domain::{ChallengeFailure, Entered, Failure, Notice};

/// What the server answered to a sign-in. The tokens never print their text.
#[derive(Debug)]
pub(super) enum Answer {
    Tokens(Credentials),
    Challenge(Token),
}

/// Which attempt an answer belongs to.
#[derive(Debug, Clone)]
pub(super) struct Stamp {
    /// Rises with each attempt.
    pub(super) number: u64,
    /// The session when its first request started.
    pub(super) scope: RequestScope,
}

/// The session, the pending challenge and the order of the attempts, shared by every screen.
#[derive(Debug)]
pub struct Desk {
    session: Arc<Session>,
    pending: Pending,
    begun: AtomicU64,
    /// The newest attempt that signed in or got a challenge. It is held while an answer lands,
    /// which can wait for the secret store: no command may take it.
    won: Mutex<u64>,
}

impl Desk {
    /// A desk over `session` with no challenge.
    #[must_use]
    pub fn new(session: Arc<Session>) -> Self {
        Self {
            session,
            pending: Pending::default(),
            begun: AtomicU64::new(0),
            won: Mutex::new(0),
        }
    }

    /// The number of a new attempt.
    pub(super) fn begin(&self) -> u64 {
        self.begun.fetch_add(1, Ordering::AcqRel).saturating_add(1)
    }

    /// The session now. It can wait for the secret store.
    pub(super) fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    /// The pending challenge. It can wait for the secret store, so it is not for the main thread.
    #[must_use]
    pub fn challenge(&self) -> Challenge {
        self.pending.read(&self.scope())
    }

    /// Clears the pending challenge. It touches memory only.
    pub fn clear_challenge(&self) {
        self.pending.clear();
    }

    /// The number of the pending challenge. It touches memory only.
    pub(super) fn challenge_number(&self) -> Result<u64, ChallengeFailure> {
        self.pending.number().map_err(|gone| lost(&gone))
    }

    /// The pending challenge `number` got, unless the session changed since. It can wait for the
    /// secret store.
    pub(super) fn claim(&self, number: u64) -> Result<Claim, ChallengeFailure> {
        let claimed = self.pending.claim(number, &self.scope());
        claimed.map_err(|gone| lost(&gone))
    }

    /// Clears the challenge `number` got, and not a later one. It touches memory only.
    pub(super) fn forget(&self, number: u64) {
        self.pending.clear_own(number);
    }

    /// Takes the notice that a challenge expired. It touches memory only.
    pub(super) fn take_notice(&self) -> Option<Notice> {
        let expired = self.pending.take_notice();
        expired.then_some(Notice::ChallengeExpired)
    }

    /// Clears the pending challenge each time the user is signed out, until the session is gone.
    ///
    /// The watch is made by the call, so a sign-out before the first poll is seen too.
    pub fn follow_session(self: Arc<Self>) -> impl Future<Output = ()> + Send + 'static {
        let auth = self.session.auth_state();
        follow(self, auth)
    }

    /// The comparison keeps a challenge that a later sign-in got before this ran.
    fn signed(&self, state: &AuthState) {
        let signed_out = *state == AuthState::SignedOut;
        signed_out.then(|| self.pending.forget_notice());
        signed_out
            .then(|| self.scope())
            .iter()
            .for_each(|now| self.pending.clear_outdated(now));
    }

    /// Applies an answer, unless a newer attempt has won or the session has changed since. It
    /// can wait for the secret store.
    pub(super) fn land(
        &self,
        stamp: &Stamp,
        answer: Result<Answer, Failure>,
    ) -> Result<Entered, Failure> {
        let mut won = self.won.lock().unwrap_or_else(PoisonError::into_inner);
        let result = ensure_newest(stamp, *won)
            .and(answer)
            .and_then(|answer| self.apply(stamp, answer));
        *won = result.map_or(*won, |_| stamp.number);
        self.after(result);
        drop(won);
        result
    }

    /// A sign-in and a failure clear the challenge. A dropped answer says nothing about it.
    fn after(&self, result: Result<Entered, Failure>) {
        match result {
            Ok(Entered::MfaRequired) | Err(Failure::Superseded) => (),
            Ok(Entered::SignedIn) => self.entered(),
            Err(_) => self.clear_challenge(),
        }
    }

    /// Somebody signed in: neither the challenge nor the notice of one is for them.
    fn entered(&self) {
        self.clear_challenge();
        self.pending.forget_notice();
    }

    /// Applies the answer to a verify of the challenge `number` got, by the rules of
    /// [`Desk::land`]. A sign-in clears the challenge and an expired one is cleared with the
    /// notice; any other failure leaves it for another code. It can wait for the secret store.
    pub(super) fn land_verified(
        &self,
        stamp: &Stamp,
        (number, answer): (u64, Result<Credentials, ChallengeFailure>),
    ) -> Result<(), ChallengeFailure> {
        let mut won = self.won.lock().unwrap_or_else(PoisonError::into_inner);
        let result = ensure_newest(stamp, *won)
            .map_err(ChallengeFailure::Other)
            .and(answer)
            .and_then(|credentials| self.store_verified(stamp, credentials));
        *won = result.map_or(*won, |()| stamp.number);
        match result {
            Ok(()) => self.entered(),
            Err(ChallengeFailure::Expired) => self.pending.expire(number),
            Err(_) => (),
        }
        drop(won);
        result
    }

    fn store_verified(
        &self,
        stamp: &Stamp,
        credentials: Credentials,
    ) -> Result<(), ChallengeFailure> {
        let stored = self.store(stamp, credentials);
        stored.map(drop).map_err(ChallengeFailure::Other)
    }

    fn apply(&self, stamp: &Stamp, answer: Answer) -> Result<Entered, Failure> {
        match answer {
            Answer::Tokens(credentials) => self.store(stamp, credentials),
            Answer::Challenge(token) => self.hold(stamp, token),
        }
    }

    fn store(&self, stamp: &Stamp, credentials: Credentials) -> Result<Entered, Failure> {
        stored(self.session.store_sign_in_for(&stamp.scope, credentials))
    }

    /// Holds the challenge, then looks at the session: a sign-out between the two clears it,
    /// whichever sees the other.
    fn hold(&self, stamp: &Stamp, token: Token) -> Result<Entered, Failure> {
        let before = self.scope();
        ensure_same(stamp, &before)?;
        let claim = Claim {
            token,
            scope: before,
        };
        self.pending.replace(stamp.number, claim);
        let after = self.scope();
        self.pending.clear_outdated(&after);
        ensure_same(stamp, &after).map(|()| Entered::MfaRequired)
    }
}

const fn lost(gone: &Challenge) -> ChallengeFailure {
    match gone {
        Challenge::Expired => ChallengeFailure::Expired,
        Challenge::Missing | Challenge::Pending(_) => ChallengeFailure::NoChallenge,
    }
}

fn ensure_newest(stamp: &Stamp, won: u64) -> Result<(), Failure> {
    (stamp.number >= won)
        .then_some(())
        .ok_or(Failure::Superseded)
}

fn ensure_same(stamp: &Stamp, now: &RequestScope) -> Result<(), Failure> {
    stamp
        .scope
        .is_current(now)
        .then_some(())
        .ok_or(Failure::Superseded)
}

async fn follow(desk: Arc<Desk>, mut auth: Watch<AuthState>) {
    while let Some(state) = auth.changed().await {
        desk.signed(&state);
    }
}

/// A write that may pass later leaves the user signed in: `session` keeps the tokens in memory
/// and writes them at its next call.
const fn stored(result: Result<(), SignInError>) -> Result<Entered, Failure> {
    match result {
        Ok(()) | Err(SignInError::Session(SessionError::Store(SecretStoreError::Transient))) => {
            Ok(Entered::SignedIn)
        }
        Err(SignInError::Superseded) => Err(Failure::Superseded),
        Err(SignInError::NoIdentity) => Err(Failure::Unexpected),
        Err(SignInError::Session(_)) => Err(Failure::NotStored),
    }
}
