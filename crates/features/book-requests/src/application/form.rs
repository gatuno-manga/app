//! The object of the request form: a state a subscriber sees at once, and the commands that set
//! a field and submit.
//!
//! A command changes the state at once and in memory; only the submit starts a task. Whether a
//! submit starts is decided and recorded in one step, so two of them send one request. The form
//! belongs to the user who was signed in when it was opened: when the user changes it is emptied
//! and its request dropped, so no one sends what another typed.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::{ErrorCode, RequestScope, UserId};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::application::Ports;
use crate::application::hub::Order;
use crate::domain::{BookRequest, Draft, Field, FormState, SubmitError, UserChanges};

/// Whether the object takes commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
}

/// What is behind the state. Its lock is held for steps in memory only.
#[derive(Debug)]
struct Work {
    phase: Phase,
    /// Whose form it is.
    owner: Option<UserId>,
    /// Counts the times the form was emptied, so a submit from before cannot publish.
    turn: u64,
    submit: Option<JoinHandle<()>>,
}

impl Work {
    /// Drops the submit in flight, if there is one.
    fn cancel(&mut self) {
        self.submit.take().iter().for_each(JoinHandle::abort);
    }
}

#[derive(Debug)]
struct Shared {
    ports: Ports,
    state: watch::Sender<FormState>,
    work: Mutex<Work>,
}

/// One request form screen. Dropping it closes it.
#[derive(Debug)]
pub struct FormScreen {
    shared: Arc<Shared>,
    runtime: Handle,
    follower: JoinHandle<()>,
}

/// One submit: what to send, for whom, and the turn of the form it belongs to.
struct Submission {
    draft: Draft,
    owner: Option<UserId>,
    turn: u64,
}

impl FormScreen {
    /// An empty form of the user who is signed in now.
    pub(crate) fn open(ports: &Ports, runtime: &Handle) -> Self {
        // Subscribed before the user is read, so no change between the two is missed.
        let changes = ports.accounts.watch();
        let shared = Arc::new(Shared {
            ports: ports.clone(),
            state: watch::Sender::new(FormState::empty()),
            work: Mutex::new(Work {
                phase: Phase::Open,
                owner: ports.accounts.user(),
                turn: 0,
                submit: None,
            }),
        });
        let follower = runtime.spawn(follow(Arc::clone(&shared), changes));
        Self {
            shared,
            runtime: runtime.clone(),
            follower,
        }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> FormState {
        self.shared.state.borrow().clone()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<FormState> {
        self.shared.state.subscribe()
    }

    /// Sets the text of a field (`REQ-C6`). It does nothing while the request is being sent,
    /// after it was, and after the close.
    pub fn set(&self, field: Field, text: &str) {
        let shared = &self.shared;
        let edit = |state: &mut FormState| state.edit(field, text);
        when_open(shared, |_| change(shared, edit));
    }

    /// The submit command (`REQ-C7`, `REQ-C8`): sends the request when the form is ready, and
    /// does nothing otherwise, so a second submit while one runs sends nothing.
    pub fn submit(&self) {
        when_open(&self.shared, |work| start(self, work));
    }

    /// Closes the object: drops the request in flight and makes every later command do nothing.
    /// The server may still create a request it already received, so the open lists load again
    /// when one was in flight.
    pub fn close(&self) {
        self.follower.abort();
        close(&self.shared);
    }
}

impl Drop for FormScreen {
    fn drop(&mut self) {
        self.close();
    }
}

fn locked(work: &Mutex<Work>) -> MutexGuard<'_, Work> {
    work.lock().unwrap_or_else(PoisonError::into_inner)
}

fn close(shared: &Shared) {
    let mut work = locked(&shared.work);
    work.phase = Phase::Closed;
    let in_flight = work.submit.is_some();
    work.cancel();
    drop(work);
    if in_flight {
        shared.ports.hub.tell(&Order::Reload);
    }
}

fn when_open(shared: &Shared, act: impl FnOnce(&mut Work)) {
    let mut work = locked(&shared.work);
    if work.phase == Phase::Open {
        act(&mut work);
    }
}

fn change(shared: &Shared, edit: impl FnOnce(&mut FormState) -> bool) {
    shared.state.send_if_modified(edit);
}

fn start(screen: &FormScreen, work: &mut Work) {
    let mut started = None;
    screen.shared.state.send_if_modified(|state| {
        started = state.submit();
        started.is_some()
    });
    if let Some(draft) = started {
        let submission = Submission {
            draft,
            owner: work.owner.clone(),
            turn: work.turn,
        };
        let sending = send(Arc::clone(&screen.shared), submission);
        work.submit = Some(screen.runtime.spawn(sending));
    }
}

async fn send(shared: Arc<Shared>, submission: Submission) {
    // Not in the command: this can wait for the secret store.
    let scope = shared.ports.accounts.scope();
    let turn = submission.turn;
    let outcome = create(&shared.ports, &scope, submission).await;
    when_open(&shared, |work| finish(&shared, (work, turn), outcome));
}

fn finish(shared: &Shared, (work, turn): (&mut Work, u64), outcome: Result<(), SubmitError>) {
    if work.turn == turn {
        // The handle is this task's own: dropping it detaches, it does not abort.
        work.submit = None;
        shared.state.send_modify(|state| state.finish(outcome));
    }
}

/// Creates the request and hands it to the cache and the open lists before the form says "sent".
///
/// Known limit: the owner is checked against `scope`, and the client reads the scope and the
/// token itself when the request starts, with no wait in between. A user replaced by another in
/// that instant, with no sign-out, would have the draft sent as the other. The answer is dropped
/// then, but the server has the request; only a client that takes the scope could refuse it.
async fn create(
    ports: &Ports,
    scope: &RequestScope,
    submission: Submission,
) -> Result<(), SubmitError> {
    if scope.user_id().is_none() {
        return Err(SubmitError::Failed(ErrorCode::Unauthorized));
    }
    if scope.user_id() != submission.owner.as_ref() {
        return Err(SubmitError::Failed(ErrorCode::SessionEnded));
    }
    let answer = ports.requests.create(submission.draft).await;
    if answer == Err(SubmitError::Unconfirmed) {
        ports.hub.tell(&Order::Reload);
    }
    answer.map(|request| announce(ports, scope, request))
}

/// Recorded first: a page asked for before the creation may be on its way to the cache or to a
/// list (`Journal`).
fn announce(ports: &Ports, scope: &RequestScope, request: BookRequest) {
    ports.hub.journal.record(scope, &request);
    ports.requests.save(scope, &request);
    ports.hub.tell(&Order::Created(scope.clone(), request));
}

/// Empties the form when another user, or none, takes the place of its owner.
async fn follow(shared: Arc<Shared>, mut changes: Box<dyn UserChanges>) {
    loop {
        let user = changes.next().await;
        when_open(&shared, |work| hand_over(&shared, work, user));
    }
}

fn hand_over(shared: &Shared, work: &mut Work, user: Option<UserId>) {
    if work.owner == user {
        return;
    }
    work.cancel();
    work.owner = user;
    work.turn = work.turn.saturating_add(1);
    shared.state.send_replace(FormState::empty());
}
