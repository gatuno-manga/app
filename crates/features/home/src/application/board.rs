//! The state of the screen and whether the screen is open, under one lock.
//!
//! Aborting a task does not stop the step it is in: a task that runs as the screen closes goes on
//! to its next wait, takes a command given after the close, and sends its request. So the close is
//! told here too, where every task writes: after it nothing changes the state and no load begins.

use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::watch;

use crate::domain::State;

/// The state, and whether it may still change.
#[derive(Debug)]
pub(super) struct Board {
    state: watch::Sender<State>,
    /// Read and set with the state locked only.
    closed: AtomicBool,
}

impl Board {
    pub(super) fn new(first: State) -> Self {
        Self {
            state: watch::Sender::new(first),
            closed: AtomicBool::new(false),
        }
    }

    pub(super) fn state(&self) -> State {
        self.state.borrow().clone()
    }

    /// What `look` finds in the state, without a copy of the whole.
    pub(super) fn read<T>(&self, look: impl FnOnce(&State) -> T) -> T {
        look(&self.state.borrow())
    }

    pub(super) fn watch(&self) -> watch::Receiver<State> {
        self.state.subscribe()
    }

    /// Changes the state. `change` answers whether it did, and only then the subscribers wake. It
    /// is not called once the screen is closed; the answer is whether it was called.
    pub(super) fn change(&self, change: impl FnOnce(&mut State) -> bool) -> bool {
        let mut open = false;
        self.state
            .send_if_modified(|state| self.step(state, (&mut open, change)));
        open
    }

    /// Changes the state and wakes the subscribers, unless the screen is closed.
    pub(super) fn put(&self, change: impl FnOnce(&mut State)) {
        self.change(|state| changed(state, change));
    }

    fn step(
        &self,
        state: &mut State,
        (open, change): (&mut bool, impl FnOnce(&mut State) -> bool),
    ) -> bool {
        *open = !self.closed.load(Ordering::Relaxed);
        *open && change(state)
    }

    fn shut(&self) -> bool {
        self.closed.store(true, Ordering::Relaxed);
        false
    }

    /// Keeps the state as it is from here on.
    pub(super) fn close(&self) {
        self.state.send_if_modified(|_| self.shut());
    }
}

/// A change that always wakes the subscribers.
fn changed(state: &mut State, change: impl FnOnce(&mut State)) -> bool {
    change(state);
    true
}
