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
//!    profile and the cached tag and author lists are removed, each at most 2 s;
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
    Boxed, Cancels, LogoutPort, PendingPort, Ports, RealtimePort, SessionPort, StepFailed, Stop,
    Taken, Wipes,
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
        let wipe = Arc::clone(&ports.lists);
        let inner = Arc::new(Sequence::new(ports));
        let Signals {
            auth,
            saved_sign_ins,
            session_ended,
        } = signals;
        let tasks = vec![
            runtime.spawn(on_ended(Arc::clone(&inner), session_ended)),
            runtime.spawn(on_saved(Arc::clone(&inner), saved_sign_ins)),
            runtime.spawn(on_user(wipe, auth)),
        ];
        Self { inner, tasks }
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
    while saved.changed().await.is_some() {
        inner.signed_in();
    }
}

/// The server filters the lists by the user, so a list of one user is not another's.
async fn on_user(lists: Arc<dyn Wipes>, mut auth: Watch<AuthState>) {
    let mut last = auth.current().user_id().cloned();
    while let Some(state) = auth.changed().await {
        last = after_change(&*lists, last, &state).await;
    }
}

/// Removes the lists when a user other than the last one is signed in; returns the last user.
async fn after_change(
    lists: &dyn Wipes,
    last: Option<UserId>,
    state: &AuthState,
) -> Option<UserId> {
    let user = state.user_id().cloned();
    log_lists(wipe_for_other(lists, (&last, &user)).await);
    user.or(last)
}

async fn wipe_for_other(
    lists: &dyn Wipes,
    users: (&Option<UserId>, &Option<UserId>),
) -> Result<(), StepFailed> {
    match users {
        (Some(before), Some(now)) if before != now => lists.wipe().await,
        _ => Ok(()),
    }
}

fn log_lists(done: Result<(), StepFailed>) {
    done.unwrap_or_else(|_| tracing::warn!("the cached lists of the last user were kept"));
}
