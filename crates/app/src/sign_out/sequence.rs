//! The sequence itself (#555), in the order of "Sign-in and sign-out" of
//! `docs/architecture/README.md`.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gatuno_session::SecretStoreError;
use tokio::sync::Mutex;
use tokio::time::timeout;

use gatuno_session::Credentials;

use super::ports::{LogoutPort, Ports, StepFailed, Stop, Taken, Wipes};

/// How long each of the three teardown calls of step 3 waits.
pub const TEARDOWN_LIMIT: Duration = Duration::from_secs(2);

/// How long the logout call of step 4 waits.
pub const LOGOUT_LIMIT: Duration = Duration::from_secs(5);

/// What a sign-out leaves behind in the secret store. The command returns it after step 4;
/// nothing of it is shown to the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignOutResult {
    /// No session entry is stored.
    Cleared,
    /// The clear failed and the "clear session pending" field is set: the next start clears.
    MarkedPending,
    /// The clear failed and the field could not be set: an entry may remain.
    MayRemain,
}

/// The sequence over its ports, shared with the tasks that follow the session.
#[derive(Debug)]
pub struct Sequence {
    ports: Ports,
    /// Held for a whole run, so two runs never interleave.
    turn: Mutex<()>,
    /// Whether this process set the field and has not reset it since.
    marked: AtomicBool,
}

impl Sequence {
    /// The state over `ports`.
    #[must_use]
    pub fn new(ports: Ports) -> Self {
        Self {
            ports,
            turn: Mutex::new(()),
            marked: AtomicBool::new(false),
        }
    }

    /// Runs the sequence from any auth state and returns what it left in the secret store.
    pub async fn run(&self) -> SignOutResult {
        let _turn = self.turn.lock().await;
        // The scope of every domain is read before the bump: one read after it is the new one.
        let stops: Vec<Stop> = self
            .ports
            .cancels
            .iter()
            .map(|domain| domain.capture())
            .collect();
        // Steps 1 and 2, with no await and no wait on the network or on another crate.
        let taken = self.ports.session.detach();
        let result = self.settle(taken.cleared);
        self.teardown(stops).await;
        self.logout(taken).await;
        result
    }

    /// Resets the field when a sign-in's tokens were saved while this process holds it set.
    pub fn signed_in(&self) {
        let owed = self.marked.swap(false, Ordering::SeqCst);
        let reset = owed.then(|| self.ports.pending.reset());
        reset
            .and_then(Result::err)
            .into_iter()
            .for_each(|StepFailed| self.reset_failed());
    }

    /// The field stays pending, and this process still owes its reset.
    fn reset_failed(&self) {
        tracing::warn!("the clear-session-pending field could not be reset");
        self.marked.store(true, Ordering::SeqCst);
    }

    /// The outcome of the clear of step 2: a second try, then the field.
    fn settle(&self, first: Result<(), SecretStoreError>) -> SignOutResult {
        let outcome = first.or_else(|_| self.ports.session.clear_again());
        outcome.map_or_else(|error| self.failed(error), |()| self.cleared())
    }

    /// Nothing is stored any more, so a field this process set is reset.
    fn cleared(&self) -> SignOutResult {
        self.signed_in();
        SignOutResult::Cleared
    }

    fn failed(&self, error: SecretStoreError) -> SignOutResult {
        tracing::warn!(?error, "the session entries could not be cleared");
        self.ports
            .pending
            .set()
            .map_or_else(|_| field_unset(), |()| self.marked_pending())
    }

    fn marked_pending(&self) -> SignOutResult {
        self.marked.store(true, Ordering::SeqCst);
        SignOutResult::MarkedPending
    }

    /// Step 3: realtime, sync and the cached data, each bounded, none waiting for another.
    async fn teardown(&self, stops: Vec<Stop>) {
        let ports = &self.ports;
        tokio::join!(
            bounded("realtime", ports.realtime.disconnect()),
            bounded("cancel", cancel_all(stops)),
            bounded("profile", wipe(&*ports.profile)),
            bounded("lists", wipe(&*ports.lists)),
        );
    }

    /// Step 4: logout with the detached tokens, no refresh, best effort. There is nothing to
    /// send when the session held none.
    async fn logout(&self, taken: Taken) {
        logout(&*self.ports.logout, taken.credentials).await;
    }
}

async fn logout(port: &dyn LogoutPort, credentials: Option<Credentials>) {
    if let Some(held) = credentials {
        log_logout(timeout(LOGOUT_LIMIT, port.logout(held)).await.ok());
    }
}

fn log_logout(answer: Option<Result<(), StepFailed>>) {
    answer.map_or_else(logout_late, log_reply);
}

fn log_reply(reply: Result<(), StepFailed>) {
    reply.unwrap_or_else(|_| tracing::info!("the logout call failed"));
}

fn logout_late() {
    tracing::info!("the logout call ran out of time");
}

fn field_unset() -> SignOutResult {
    tracing::warn!("the clear-session-pending field could not be set");
    SignOutResult::MayRemain
}

async fn cancel_all(stops: Vec<Stop>) {
    for stop in stops {
        stop().await;
    }
}

async fn wipe(wipes: &dyn Wipes) {
    log_wipe(wipes.name(), wipes.wipe().await);
}

fn log_wipe(name: &'static str, done: Result<(), StepFailed>) {
    done.unwrap_or_else(|_| tracing::warn!(wipe = name, "a sign-out wipe failed"));
}

/// Waits for one call of step 3 at most [`TEARDOWN_LIMIT`]; a call that runs out is dropped.
async fn bounded(call: &'static str, work: impl Future<Output = ()>) {
    timeout(TEARDOWN_LIMIT, work)
        .await
        .unwrap_or_else(|_| ran_out(call));
}

fn ran_out(call: &'static str) {
    tracing::warn!(call, "a sign-out teardown call ran out of time");
}
