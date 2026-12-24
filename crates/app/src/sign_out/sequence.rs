//! The sequence itself (#555), in the order of "Sign-in and sign-out" of
//! `docs/architecture/README.md`.

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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

/// What the three wipes of a sign-out answered: profile, lists, books.
type Wiped = (
    Result<(), StepFailed>,
    Result<(), StepFailed>,
    Result<(), StepFailed>,
);

/// The sequence over its ports, shared with the tasks that follow the session.
#[derive(Debug)]
pub struct Sequence {
    ports: Ports,
    /// Held for a whole run, so two runs never interleave.
    turn: Mutex<()>,
    /// Whether this process set the field and has not reset it since.
    marked: AtomicBool,
    /// The saved-sign-in count when the last run took the tokens out.
    detached_at: AtomicU64,
}

impl Sequence {
    /// The state over `ports`.
    #[must_use]
    pub fn new(ports: Ports) -> Self {
        Self {
            ports,
            turn: Mutex::new(()),
            marked: AtomicBool::new(false),
            detached_at: AtomicU64::new(0),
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
        self.detached_at
            .store(self.ports.session.saved_sign_ins(), Ordering::SeqCst);
        let result = self.settle(taken.cleared);
        self.teardown(stops).await;
        self.logout(taken).await;
        result
    }

    /// A sign-in's tokens were saved, `count` sign-ins so far. Resets the field when this
    /// process set it, unless that sign-in is one the last run already took the tokens of: a
    /// late report of it must not reset a field set after it. It waits for a run in progress.
    pub async fn saved(&self, count: u64) {
        let _turn = self.turn.lock().await;
        let after = Some(count).filter(|saved| *saved > self.detached_at.load(Ordering::SeqCst));
        let () = after.map_or((), |_| self.reset_owed());
    }

    /// Resets the field when this process holds it set.
    fn reset_owed(&self) {
        let owed = self.marked.swap(false, Ordering::SeqCst);
        let reset = owed.then(|| self.ports.pending.reset());
        reset
            .and_then(Result::err)
            .into_iter()
            .for_each(|StepFailed| self.reset_failed());
    }

    /// The start step that follows the stores: runs the wipes a failed sign-out left, before
    /// anything reads the data.
    pub async fn finish_wipes(&self) {
        let _turn = self.turn.lock().await;
        finish(self).await;
    }

    /// A user other than the last one signed in with no sign-out between: the lists and the
    /// books the last user cached go. A failure sets the wipe marker.
    pub async fn user_changed(&self) {
        let _turn = self.turn.lock().await;
        let ports = &self.ports;
        let (lists, books) = tokio::join!(wiped(&*ports.lists), wiped(&*ports.books));
        let marked = lists.and(books).or_else(|_| ports.wipe_marker.set());
        marked.unwrap_or_else(|_| marker_unwritten());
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
        self.reset_owed();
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
        let ((), (), profile, lists, books) = tokio::join!(
            bounded("realtime", ports.realtime.disconnect()),
            bounded("cancel", cancel_all(stops)),
            wiped(&*ports.profile),
            wiped(&*ports.lists),
            wiped(&*ports.books),
        );
        self.note_wipes((profile, lists, books));
    }

    /// The wipes that finished clear the marker; one that did not sets it.
    fn note_wipes(&self, results: Wiped) {
        let (profile, lists, books) = results;
        let all = profile.and(lists).and(books);
        let marker = &self.ports.wipe_marker;
        let settled = all.map_or_else(|_| marker.set(), |()| marker.clear());
        settled.unwrap_or_else(|_| marker_unwritten());
    }

    /// The three wipes of a sign-out, again.
    async fn wipe_owed(&self) {
        let ports = &self.ports;
        let (profile, lists, books) = tokio::join!(
            wiped(&*ports.profile),
            wiped(&*ports.lists),
            wiped(&*ports.books)
        );
        self.note_wipes((profile, lists, books));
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

/// Runs the owed wipes when the marker is set.
async fn finish(sequence: &Sequence) {
    if sequence.ports.wipe_marker.is_set() {
        sequence.wipe_owed().await;
    }
}

/// One wipe, bounded by [`TEARDOWN_LIMIT`] with its one retry inside the bound. A wipe that
/// runs out of time counts as failed: its blocking work may still finish, and the marker
/// makes the next start check.
async fn wiped(wipes: &dyn Wipes) -> Result<(), StepFailed> {
    let done = timeout(TEARDOWN_LIMIT, attempts(wipes)).await;
    done.unwrap_or_else(|_| ran_out_wipe(wipes.name()))
}

async fn attempts(wipes: &dyn Wipes) -> Result<(), StepFailed> {
    let first = wipes.wipe().await;
    log_wipe(wipes.name(), first);
    match first {
        Ok(()) => Ok(()),
        Err(StepFailed) => retry(wipes).await,
    }
}

async fn retry(wipes: &dyn Wipes) -> Result<(), StepFailed> {
    let again = wipes.wipe().await;
    log_wipe(wipes.name(), again);
    again
}

fn log_wipe(name: &'static str, done: Result<(), StepFailed>) {
    done.unwrap_or_else(|_| tracing::warn!(wipe = name, "a sign-out wipe failed"));
}

fn ran_out_wipe(name: &'static str) -> Result<(), StepFailed> {
    tracing::warn!(wipe = name, "a sign-out wipe ran out of time");
    Err(StepFailed)
}

fn marker_unwritten() {
    tracing::warn!("the wipe-pending marker could not be written");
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
