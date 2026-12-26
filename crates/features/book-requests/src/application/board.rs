//! The state of the list, and whether the list is open.
//!
//! Aborting the task of the list does not stop the step it is in: a task that runs as the list
//! closes goes on to its next wait, takes a command given after the close, and sends its request.
//! So the close is told here too, where the task writes: after it nothing changes the state and no
//! load begins.

use std::sync::{Mutex, PoisonError};

use tokio::sync::watch;

use crate::domain::ListState;

/// The state, which changes until the list closes.
#[derive(Debug)]
pub(super) struct Board {
    /// `None` once the list is closed, which ends the stream of its subscribers.
    changes: Mutex<Option<watch::Sender<ListState>>>,
    state: watch::Receiver<ListState>,
}

impl Board {
    pub(super) fn new(first: ListState) -> Self {
        let (changes, state) = watch::channel(first);
        Self {
            changes: Mutex::new(Some(changes)),
            state,
        }
    }

    /// The state now; after the close, the last one.
    pub(super) fn state(&self) -> watch::Ref<'_, ListState> {
        self.state.borrow()
    }

    pub(super) fn watch(&self) -> watch::Receiver<ListState> {
        let mut state = self.state.clone();
        // A clone of a receiver nobody waits on has the first values still to see.
        state.mark_unchanged();
        state
    }

    /// Changes the state and wakes the subscribers. `false` when the list is closed: nothing
    /// changes, and the load that was to follow must not start.
    pub(super) fn put(&self, change: impl FnOnce(&mut ListState)) -> bool {
        let changes = self.changes.lock().unwrap_or_else(PoisonError::into_inner);
        let sender = changes.as_ref();
        let open = sender.map(|state| state.send_modify(change)).is_some();
        drop(changes);
        open
    }

    /// Keeps the state as it is from here on.
    pub(super) fn close(&self) {
        let mut changes = self.changes.lock().unwrap_or_else(PoisonError::into_inner);
        *changes = None;
    }
}
