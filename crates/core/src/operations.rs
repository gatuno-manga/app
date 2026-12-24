//! The running operations of a crate, registered under a scope so that one call stops them all.
//!
//! Std only: the cancel signal is a flag plus the wakers of the operations waiting on it, so the
//! core tier needs no async runtime and the registry works under any executor.

use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::hash::Hash;
use std::pin::{Pin, pin};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// The operation was cancelled before it finished; whatever it was waiting for is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the operation was cancelled")]
pub struct Cancelled;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A one-way flag: while it is down it holds the wakers waiting for it; once raised it holds
/// nothing.
#[derive(Debug)]
struct Signal {
    waiting: Mutex<Option<Vec<Waker>>>,
}

impl Signal {
    const fn new() -> Self {
        Self {
            waiting: Mutex::new(Some(Vec::new())),
        }
    }

    fn raise(&self) {
        let waiting = locked(&self.waiting).take();
        waiting.into_iter().flatten().for_each(Waker::wake);
    }

    fn is_raised(&self) -> bool {
        locked(&self.waiting).is_none()
    }

    /// Ready when the flag is up; otherwise remembers the waker of the task asking.
    fn poll(&self, waker: &Waker) -> Poll<()> {
        let mut waiting = locked(&self.waiting);
        waiting
            .as_mut()
            .map_or(Poll::Ready(()), |wakers| remember(wakers, waker))
    }
}

fn remember(wakers: &mut Vec<Waker>, waker: &Waker) -> Poll<()> {
    let known = wakers.iter().any(|each| each.will_wake(waker));
    (!known)
        .then(|| wakers.push(waker.clone()))
        .into_iter()
        .for_each(drop);
    Poll::Pending
}

#[derive(Debug)]
struct Entry {
    ticket: u64,
    live: usize,
    cancel: Arc<Signal>,
}

impl Entry {
    /// One operation fewer; the number still registered.
    const fn leave(&mut self) -> usize {
        self.live = self.live.saturating_sub(1);
        self.live
    }
}

#[derive(Debug)]
struct State<K> {
    next_id: u64,
    entries: HashMap<K, Entry>,
}

/// The operations running now, by scope.
#[derive(Debug)]
pub struct Operations<K> {
    state: Mutex<State<K>>,
}

impl<K> Default for Operations<K> {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                next_id: 0,
                entries: HashMap::new(),
            }),
        }
    }
}

impl<K: Hash + Eq + Clone> Operations<K> {
    /// Registers an operation under `scope`.
    pub fn register(self: &Arc<Self>, scope: &K) -> Registration<K> {
        let mut guard = locked(&self.state);
        let state = &mut *guard;
        let fresh = state.next_id;
        state.next_id = fresh.saturating_add(1);
        let entry = state.entries.entry(scope.clone()).or_insert_with(|| Entry {
            ticket: fresh,
            live: 0,
            cancel: Arc::new(Signal::new()),
        });
        entry.live = entry.live.saturating_add(1);
        let (ticket, cancelled) = (entry.ticket, Arc::clone(&entry.cancel));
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
    pub fn cancel(&self, scope: &K) {
        let entry = locked(&self.state).entries.remove(scope);
        entry
            .map(|stopped| stopped.cancel.raise())
            .unwrap_or_default();
    }

    fn release(&self, scope: &K, ticket: u64) {
        let mut state = locked(&self.state);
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
pub struct Registration<K: Hash + Eq + Clone> {
    operations: Arc<Operations<K>>,
    scope: K,
    ticket: u64,
    cancelled: Arc<Signal>,
}

impl<K: Hash + Eq + Clone + Send + Sync> Registration<K> {
    /// Whether the scope was cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.is_raised()
    }

    /// Runs `work`, dropping it when the scope is cancelled: what it waits for is not awaited
    /// any more and nothing after its await point runs.
    ///
    /// # Errors
    /// [`Cancelled`] when the scope was cancelled before `work` finished.
    pub async fn run<T>(&self, work: impl Future<Output = T>) -> Result<T, Cancelled> {
        let mut work = pin!(work);
        poll_fn(|context| step(&self.cancelled, work.as_mut(), context)).await
    }
}

/// One poll of the work, unless the scope was cancelled: the cancel comes first.
fn step<T>(
    signal: &Signal,
    work: Pin<&mut impl Future<Output = T>>,
    context: &mut Context<'_>,
) -> Poll<Result<T, Cancelled>> {
    match signal.poll(context.waker()) {
        Poll::Ready(()) => Poll::Ready(Err(Cancelled)),
        Poll::Pending => work.poll(context).map(Ok),
    }
}

impl<K: Hash + Eq + Clone> Drop for Registration<K> {
    fn drop(&mut self) {
        self.operations.release(&self.scope, self.ticket);
    }
}

#[cfg(test)]
mod tests {
    use std::future::{pending, ready};
    use std::sync::Arc;
    use std::task::{Context, Poll, Waker};

    use crate::operations::{Cancelled, Operations};

    fn poll_once<F: std::future::Future>(future: std::pin::Pin<&mut F>) -> Poll<F::Output> {
        future.poll(&mut Context::from_waker(Waker::noop()))
    }

    #[test]
    fn finished_work_returns_its_output() {
        let operations = Arc::new(Operations::<u8>::default());
        let registration = operations.register(&1);
        let mut run = std::pin::pin!(registration.run(ready(7)));
        assert_eq!(poll_once(run.as_mut()), Poll::Ready(Ok(7)));
    }

    #[test]
    fn a_cancel_stops_waiting_work_and_only_its_scope() {
        let operations = Arc::new(Operations::<u8>::default());
        let first = operations.register(&1);
        let other = operations.register(&2);
        let mut run = std::pin::pin!(first.run(pending::<()>()));
        assert_eq!(poll_once(run.as_mut()), Poll::Pending);
        operations.cancel(&1);
        assert_eq!(poll_once(run.as_mut()), Poll::Ready(Err(Cancelled)));
        assert!(first.is_cancelled() && !other.is_cancelled());
    }

    #[test]
    fn a_registration_after_a_cancel_is_not_stopped() {
        let operations = Arc::new(Operations::<u8>::default());
        let old = operations.register(&1);
        operations.cancel(&1);
        let later = operations.register(&1);
        assert!(old.is_cancelled() && !later.is_cancelled());
        drop(old);
        operations.cancel(&1);
        assert!(later.is_cancelled());
    }
}
