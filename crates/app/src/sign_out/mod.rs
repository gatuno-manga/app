//! The sign-out flow (#555).
//!
//! [`SignOut::run`] is the one sign-out path of the app: the Logout button, a "session ended"
//! report of `gatuno-session` and the lock reset all run it. The order is in "Sign-in and
//! sign-out" of `docs/architecture/README.md`:
//!
//! 1. the scope of every domain with work in flight is read ([`Cancels::capture`]), before the
//!    bump, because a scope read after it is the new one and a cancel with it stops nothing;
//! 2. steps 1 and 2 are [`SessionPort::detach`]: signed out, tokens taken out, persisted copy
//!    cleared, generation bumped, with no await. A failed clear is tried once more, then the
//!    "clear session pending" field of the bootstrap file is set;
//! 3. realtime is disconnected, sync is cancelled with the captured scopes, and the cached
//!    profile, the cached tag and author lists and the cached books that no download pins are
//!    removed, each at most 2 s and each tried twice; a wipe that fails sets the wipe-pending
//!    marker, and the next start runs the wipes again ([`SignOut::finish_wipes`]);
//! 4. logout is called with the detached tokens, at most 5 s.
//!
//! An operation that began at the old generation and registers just after the cancel is not
//! stopped (the registration of `begin()` is not atomic with its scope read), but every write
//! it makes is `Stale` and the request it sends carries an older scope, so its answer is dropped.
//!
//! [`start`] is the start step that honours a field left pending by the last run.

mod adapters;
mod ports;
mod sequence;
mod start;

use std::sync::Arc;

use gatuno_core::UserId;
use gatuno_session::{AuthState, Watch};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

pub use adapters::Backing;
pub use ports::{
    Boxed, Cancels, LogoutPort, MarkerPort, PendingPort, Ports, RealtimePort, SessionPort,
    StepFailed, Stop, Taken, Wipes,
};
pub use sequence::{LOGOUT_LIMIT, Sequence, SignOutResult, TEARDOWN_LIMIT};
pub use start::{SignOutError, start};

/// Whether a sign-out is still pending from the last run. Returned by the bootstrap
/// entry of #402.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClearSessionPending {
    /// Nothing is pending.
    None,
    /// A sign-out was marked pending and must finish.
    Pending,
}

/// The values of `gatuno-session` the app tier follows.
#[derive(Debug, Clone)]
pub struct Signals {
    /// The auth state, for the change of user.
    pub auth: Watch<AuthState>,
    /// How many sign-ins had their tokens saved.
    pub saved_sign_ins: Watch<u64>,
    /// How many times a refresh was refused.
    pub session_ended: Watch<u64>,
}

/// The sign-out sequence and the three tasks that follow the session. Dropping it stops them.
#[derive(Debug)]
pub struct SignOut {
    inner: Arc<Sequence>,
    tasks: Vec<JoinHandle<()>>,
}

impl SignOut {
    /// Builds the sequence over `ports` and starts following `signals` on `runtime`.
    ///
    /// - A refused refresh runs the sequence.
    /// - Tokens of a sign-in saved while the field is pending in this process reset it.
    /// - A different user signed in (without a sign-out between) removes the cached lists.
    #[must_use]
    pub fn build(ports: Ports, signals: Signals, runtime: &Handle) -> Self {
        let inner = Arc::new(Sequence::new(ports));
        // Read now, not when the task first runs: a sign-in in between is a change.
        let last = signals.auth.current().user_id().cloned();
        let Signals {
            auth,
            saved_sign_ins,
            session_ended,
        } = signals;
        let tasks = vec![
            runtime.spawn(on_ended(Arc::clone(&inner), session_ended)),
            runtime.spawn(on_saved(Arc::clone(&inner), saved_sign_ins)),
            runtime.spawn(on_user(Arc::clone(&inner), (auth, last))),
        ];
        Self { inner, tasks }
    }

    /// Runs the wipes a failed sign-out left, if its marker is set. The start calls it once the
    /// stores are open, before anything reads them.
    pub async fn finish_wipes(&self) {
        self.inner.finish_wipes().await;
    }

    /// Runs the sequence from any auth state. Two runs at once are serialised: the second starts
    /// after the first returned.
    pub async fn run(&self) -> SignOutResult {
        self.inner.run().await
    }
}

impl Drop for SignOut {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
    }
}

async fn on_ended(inner: Arc<Sequence>, mut ended: Watch<u64>) {
    while ended.changed().await.is_some() {
        inner.run().await;
    }
}

async fn on_saved(inner: Arc<Sequence>, mut saved: Watch<u64>) {
    while let Some(count) = saved.changed().await {
        inner.saved(count).await;
    }
}

/// The server filters the lists and the books by the user, so those of one user are not
/// another's.
async fn on_user(inner: Arc<Sequence>, (mut auth, mut last): (Watch<AuthState>, Option<UserId>)) {
    // A change that landed before the first poll is seen too: the user now is compared with
    // the last one handled, not with the values seen in between.
    last = after_change(&inner, last, &auth.current()).await;
    while let Some(state) = auth.changed().await {
        last = after_change(&inner, last, &state).await;
    }
}

/// Removes the cached data when a user other than the last one is signed in; returns the last
/// user.
async fn after_change(inner: &Sequence, last: Option<UserId>, state: &AuthState) -> Option<UserId> {
    let user = state.user_id().cloned();
    changed_user((&last, &user), inner).await;
    user.or(last)
}

async fn changed_user(users: (&Option<UserId>, &Option<UserId>), inner: &Sequence) {
    match users {
        (Some(before), Some(now)) if before != now => inner.user_changed().await,
        _ => {}
    }
}
