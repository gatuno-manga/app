//! The pending MFA challenge: one at most, in memory only, never printed. Beside it, the notice
//! that one expired, which holds no token.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_core::RequestScope;
use gatuno_session::Token;
use serde::Deserialize;
use tokio::time::Instant;

/// What the pending challenge is when it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Challenge {
    /// There is none.
    Missing,
    /// There was one and its time is over. It is wiped by this read, so the next one is
    /// [`Challenge::Missing`].
    Expired,
    /// The token to verify a code with. It never prints its text.
    Pending(Token),
}

/// The token to verify a code with, and the session it was asked under.
#[derive(Debug)]
pub(super) struct Claim {
    pub(super) token: Token,
    pub(super) scope: RequestScope,
}

#[derive(Debug)]
struct Held {
    /// The attempt that got it, so a screen acts on its own challenge only.
    number: u64,
    token: Token,
    scope: RequestScope,
    ends: Option<Instant>,
}

/// Where the challenge is held. Its lock is held for memory only, so the main thread may clear
/// it.
#[derive(Debug, Default)]
pub(super) struct Pending {
    held: Mutex<Option<Held>>,
    /// Whether a challenge expired and nobody was told. It changes under the lock of `held`,
    /// except when it is taken.
    expired: AtomicBool,
}

impl Pending {
    fn lock(&self) -> MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The one function that clears the challenge whatever it is. The token zeroes its memory.
    pub(super) fn clear(&self) {
        self.lock().take();
    }

    /// Clears the challenge `number` got, and not a later one.
    pub(super) fn clear_own(&self, number: u64) {
        self.lock().take_if(|held| held.number == number);
    }

    /// Holds `token` of the attempt `number` in place of the one before. What was said of the one
    /// before is old news.
    pub(super) fn replace(&self, number: u64, claim: Claim) {
        let ends = lifetime(&claim.token).and_then(|lasts| Instant::now().checked_add(lasts));
        let mut held = self.lock();
        self.forget_notice();
        *held = Some(Held {
            number,
            token: claim.token,
            scope: claim.scope,
            ends,
        });
    }

    /// Clears the challenge `number` got, because its time is over, and keeps the notice.
    pub(super) fn expire(&self, number: u64) {
        let mut held = self.lock();
        let gone = held.take_if(|held| held.number == number);
        self.expired.fetch_or(gone.is_some(), Ordering::AcqRel);
        drop(held);
    }

    /// Takes the notice that a challenge expired.
    pub(super) fn take_notice(&self) -> bool {
        self.expired.swap(false, Ordering::AcqRel)
    }

    /// Drops the notice: a sign-in or a sign-out came, and it would be told out of place.
    pub(super) fn forget_notice(&self) {
        self.expired.store(false, Ordering::Release);
    }

    /// The number of the challenge now, without looking at the session, so without waiting.
    pub(super) fn number(&self) -> Result<u64, Challenge> {
        self.look(|held| held.number)
    }

    /// The challenge `number` got, for the session `now`.
    pub(super) fn claim(&self, number: u64, now: &RequestScope) -> Result<Claim, Challenge> {
        self.clear_outdated(now);
        self.look(|held| held.claimed_by(number))?
            .ok_or(Challenge::Missing)
    }

    /// What `read` finds in a challenge whose time is not over. One that is over is cleared, with
    /// the notice.
    fn look<T>(&self, read: impl FnOnce(&Held) -> T) -> Result<T, Challenge> {
        let mut held = self.lock();
        let over = held.take_if(|held| held.is_over());
        self.expired.fetch_or(over.is_some(), Ordering::AcqRel);
        let found = held.as_ref().map(read);
        drop(held);
        found.ok_or(over.map_or(Challenge::Missing, |_| Challenge::Expired))
    }

    /// Clears a challenge of another session than `now`.
    pub(super) fn clear_outdated(&self, now: &RequestScope) {
        self.lock().take_if(|held| !held.scope.is_current(now));
    }

    /// The challenge of the session `now`.
    pub(super) fn read(&self, now: &RequestScope) -> Challenge {
        self.clear_outdated(now);
        self.look(|held| Challenge::Pending(held.token.clone()))
            .unwrap_or_else(|gone| gone)
    }
}

impl Held {
    fn claimed_by(&self, number: u64) -> Option<Claim> {
        let claim = Claim {
            token: self.token.clone(),
            scope: self.scope.clone(),
        };
        (self.number == number).then_some(claim)
    }

    fn is_over(&self) -> bool {
        self.ends.is_some_and(|ends| Instant::now() >= ends)
    }
}

#[derive(Deserialize)]
struct Times {
    iat: u64,
    exp: u64,
}

/// How long the api made the token last (5 minutes unless its operator changed it). It is
/// measured from when the answer came, so the clock of the device does not matter. The monotonic
/// clock stops while the device is in deep sleep, so a challenge can be handed out after its time;
/// the server then refuses it as expired. It is never ended too early. `None` for a
/// token that does not say; the server then says when it is over.
fn lifetime(token: &Token) -> Option<Duration> {
    let payload = token.expose().split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload).ok()?;
    let times: Times = serde_json::from_slice(&bytes).ok()?;
    times.exp.checked_sub(times.iat).map(Duration::from_secs)
}
