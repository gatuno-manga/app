//! What the tasks and the commands of one page share.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_core::{RequestScope, UserId};
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::domain::{Arrangement, Changes, Notice, Order, Shelf, State};

/// The least time between two reads for a record that changed. Files end many times a second, and
/// a person reads a count no faster than this.
pub const PACE: Duration = Duration::from_millis(250);

/// What the page is built over.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The downloads, and the actions on them.
    pub shelf: Arc<dyn Shelf>,
    /// What wakes the read.
    pub changes: Arc<dyn Changes>,
}

/// What the commands and the tasks change. The lock is only ever held to read or change memory,
/// because the commands take it on the main thread.
#[derive(Debug)]
pub(super) struct Inner {
    pub(super) arrangement: Arrangement,
    pub(super) notice: Option<Notice>,
    /// The session what is shown was read in; none while nothing is.
    pub(super) scope: Option<RequestScope>,
    /// The way to the task that carries the orders out; none once the page is closed. That task
    /// ends by itself, after what it was given.
    pub(super) orders: Option<UnboundedSender<Order>>,
    pub(super) joiner: Option<JoinHandle<()>>,
}

impl Inner {
    /// Ends the commands and the reads. The actions already asked for are the user's, and go on.
    pub(super) fn stop(&mut self) {
        self.orders = None;
        self.scope = None;
        self.joiner.take().iter().for_each(JoinHandle::abort);
    }

    const fn is_open(&self) -> bool {
        self.orders.is_some()
    }

    fn is_of(&self, user: Option<&UserId>) -> bool {
        let scope = self.scope.as_ref();
        scope.is_none_or(|scope| scope.user_id() == user)
    }
}

#[derive(Debug)]
pub(super) struct Shared {
    pub(super) ports: Ports,
    pub(super) state: watch::Sender<State>,
    inner: Mutex<Inner>,
    /// Tells the joiner that `inner` changed. One that comes while it works is kept.
    pub(super) changed: Notify,
}

impl Shared {
    pub(super) fn new(
        ports: Ports,
        arrangement: Arrangement,
        orders: UnboundedSender<Order>,
    ) -> Self {
        Self {
            ports,
            state: watch::Sender::new(State::Loading),
            inner: Mutex::new(Inner {
                arrangement,
                notice: None,
                scope: None,
                orders: Some(orders),
                joiner: None,
            }),
            changed: Notify::new(),
        }
    }

    /// Locks, ignoring a poisoned lock: nothing under it is left half written.
    pub(super) fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes an open page and has it read again. A closed one is not even woken: the abort of its
    /// task takes hold where the task next waits, and a wake would let it read once more before.
    pub(super) fn update(&self, change: impl FnOnce(&mut Inner)) {
        let mut inner = self.inner();
        let open = inner.is_open().then_some(&mut *inner);
        let changed = open.map(change);
        drop(inner);
        changed
            .map(|()| self.changed.notify_one())
            .unwrap_or_default();
    }

    pub(super) fn is_open(&self) -> bool {
        self.inner().is_open()
    }

    /// Takes what is shown away when it is of a user who left. It reads memory only.
    pub(super) fn settle(&self) {
        let mut inner = self.inner();
        // Read under the lock: a page published meanwhile was checked under it too.
        let is_theirs = inner.is_of(self.ports.shelf.user().as_ref());
        let left = (inner.is_open() && !is_theirs).then_some(&mut *inner);
        left.map(|inner| clear(&self.state, inner))
            .unwrap_or_default();
        drop(inner);
    }

    /// Shows what was read in `scope`, when its user is still the one of the session.
    pub(super) fn publish(&self, scope: RequestScope, page: impl FnOnce(&mut Inner) -> State) {
        let mut inner = self.inner();
        let is_theirs = scope.user_id() == self.ports.shelf.user().as_ref();
        let open = (inner.is_open() && is_theirs).then_some(&mut *inner);
        open.map(|inner| fill(&self.state, (inner, scope), page))
            .unwrap_or_default();
        drop(inner);
    }
}

fn fill(
    state: &watch::Sender<State>,
    (inner, scope): (&mut Inner, RequestScope),
    page: impl FnOnce(&mut Inner) -> State,
) {
    // What was told to the user of the page before goes with them, and that page can be followed by this
    // one with nothing between the two.
    let before = inner.scope.as_ref().map(RequestScope::user_id);
    let is_same = before == Some(scope.user_id());
    inner.notice = inner.notice.filter(|_| is_same);
    inner.scope = Some(scope);
    let next = page(inner);
    show(state, next);
}

fn clear(state: &watch::Sender<State>, inner: &mut Inner) {
    inner.scope = None;
    show(state, State::Loading);
}

/// Shows `next`; an equal state wakes nobody.
fn show(state: &watch::Sender<State>, next: State) {
    state.send_if_modified(|now| replace(now, next));
}

fn replace(now: &mut State, next: State) -> bool {
    let changed = *now != next;
    *now = next;
    changed
}
