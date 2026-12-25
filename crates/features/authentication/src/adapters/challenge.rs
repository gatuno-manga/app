//! The pending MFA challenge: one at most, in memory only, never printed.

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

#[derive(Debug)]
struct Held {
    token: Token,
    scope: RequestScope,
    ends: Option<Instant>,
}

/// Where the challenge is held. Its lock is held for memory only, so the main thread may clear
/// it.
#[derive(Debug, Default)]
pub(super) struct Pending {
    held: Mutex<Option<Held>>,
}

impl Pending {
    fn lock(&self) -> MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The one function that clears the challenge. The token zeroes its memory.
    pub(super) fn clear(&self) {
        self.lock().take();
    }

    /// Holds `token` in place of the one before.
    pub(super) fn replace(&self, token: Token, scope: RequestScope) {
        let ends = lifetime(&token).and_then(|lasts| Instant::now().checked_add(lasts));
        *self.lock() = Some(Held { token, scope, ends });
    }

    /// Clears a challenge of another session than `now`.
    pub(super) fn clear_outdated(&self, now: &RequestScope) {
        self.lock().take_if(|held| !held.scope.is_current(now));
    }

    /// The challenge of the session `now`.
    pub(super) fn read(&self, now: &RequestScope) -> Challenge {
        self.clear_outdated(now);
        let mut held = self.lock();
        let read = held.as_ref().map_or(Challenge::Missing, read_of);
        held.take_if(|_| read == Challenge::Expired);
        drop(held);
        read
    }
}

fn read_of(held: &Held) -> Challenge {
    if held.ends.is_some_and(|ends| Instant::now() >= ends) {
        Challenge::Expired
    } else {
        Challenge::Pending(held.token.clone())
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
