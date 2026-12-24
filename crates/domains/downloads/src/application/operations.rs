//! The running operations of the crate, registered under their scope so that one call stops
//! them all.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::watch;

use gatuno_core::RequestScope;

/// The operation was cancelled before it finished; whatever it was waiting for is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the operation was cancelled")]
pub struct Cancelled;

#[derive(Debug)]
struct Entry {
    ticket: u64,
    live: usize,
    cancel: watch::Sender<bool>,
}

impl Entry {
    /// One operation fewer; the number still registered.
    const fn leave(&mut self) -> usize {
        self.live = self.live.saturating_sub(1);
        self.live
    }
}

#[derive(Debug, Default)]
struct State {
    next_id: u64,
    entries: HashMap<RequestScope, Entry>,
}

/// The operations running now, by scope.
#[derive(Debug, Default)]
pub(super) struct Operations {
    state: Mutex<State>,
}

impl Operations {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Registers an operation under `scope`.
    pub(super) fn register(self: &Arc<Self>, scope: &RequestScope) -> Registration {
        let mut guard = self.lock();
        let state = &mut *guard;
        let fresh = state.next_id;
        state.next_id = fresh.saturating_add(1);
        let entry = state.entries.entry(scope.clone()).or_insert_with(|| Entry {
            ticket: fresh,
            live: 0,
            cancel: watch::channel(false).0,
        });
        entry.live = entry.live.saturating_add(1);
        let (ticket, cancelled) = (entry.ticket, entry.cancel.subscribe());
        drop(guard);
        Registration {
            operations: Arc::clone(self),
            scope: scope.clone(),
            ticket,
            cancelled,
        }
    }

    /// Stops every operation registered under `scope` and returns at once: it waits for neither
    /// the network nor the operations to end. An operation registered afterwards is not stopped.
    pub(super) fn cancel(&self, scope: &RequestScope) {
        let entry = self.lock().entries.remove(scope);
        entry.map(|stopped| stopped.cancel.send_replace(true));
    }

    fn release(&self, scope: &RequestScope, ticket: u64) {
        let mut state = self.lock();
        let left = state
            .entries
            .get_mut(scope)
            .filter(|entry| entry.ticket == ticket)
            .map(Entry::leave);
        state
            .entries
            .retain(|key, _| left != Some(0) || key != scope);
    }
}

/// An operation's place in the registry; dropping it leaves the registry.
#[derive(Debug)]
pub(super) struct Registration {
    operations: Arc<Operations>,
    scope: RequestScope,
    ticket: u64,
    cancelled: watch::Receiver<bool>,
}

impl Registration {
    /// Runs `work`, dropping it when the scope is cancelled: what it waits for is not awaited
    /// any more and nothing after its await point runs.
    ///
    /// # Errors
    /// [`Cancelled`] when the scope was cancelled before `work` finished.
    pub(super) async fn run<T>(&self, work: impl Future<Output = T>) -> Result<T, Cancelled> {
        let mut cancelled = self.cancelled.clone();
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|stopped| *stopped) => Err(Cancelled),
            output = work => Ok(output),
        }
    }
}

impl Drop for Registration {
    fn drop(&mut self) {
        self.operations.release(&self.scope, self.ticket);
    }
}
