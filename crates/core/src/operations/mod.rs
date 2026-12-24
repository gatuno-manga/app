//! The running operations of a crate, registered under a scope so that one call stops them all.
//!
//! Std only: the cancel signal is a flag plus the wakers of the operations waiting on it, so the
//! core tier needs no async runtime and the registry works under any executor.

use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::hash::Hash;
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

/// The operation was cancelled before it finished; whatever it was waiting for is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the operation was cancelled")]
pub struct Cancelled;

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A one-way flag: while it is down it holds the wakers waiting for it, one per waiter; once
/// raised it holds nothing.
#[derive(Debug)]
struct Signal {
    next_waiter: AtomicU64,
    waiting: Mutex<Option<Vec<(u64, Waker)>>>,
}

impl Signal {
    const fn new() -> Self {
        Self {
            next_waiter: AtomicU64::new(0),
            waiting: Mutex::new(Some(Vec::new())),
        }
    }

    fn raise(&self) {
        let waiting = locked(&self.waiting).take();
        waiting
            .into_iter()
            .flatten()
            .for_each(|(_, waker)| waker.wake());
    }

    fn is_raised(&self) -> bool {
        locked(&self.waiting).is_none()
    }

    /// Ready when the flag is up; otherwise keeps the latest waker of the waiter `key`.
    fn poll(&self, key: u64, waker: &Waker) -> Poll<()> {
        let mut waiting = locked(&self.waiting);
        waiting
            .as_mut()
            .map_or(Poll::Ready(()), |wakers| remember(wakers, key, waker))
    }

    /// The waiter is gone: its waker is not kept alive any longer.
    fn forget(&self, key: u64) {
        let mut waiting = locked(&self.waiting);
        waiting
            .as_mut()
            .map(|wakers| wakers.retain(|(each, _)| *each != key))
            .unwrap_or_default();
    }

    #[cfg(test)]
    fn waiting_len(&self) -> usize {
        locked(&self.waiting).as_ref().map_or(0, Vec::len)
    }
}

fn remember(wakers: &mut Vec<(u64, Waker)>, key: u64, waker: &Waker) -> Poll<()> {
    let slot = wakers.iter_mut().find(|(each, _)| *each == key);
    match slot {
        Some((_, known)) => known.clone_from(waker),
        None => wakers.push((key, waker.clone())),
    }
    Poll::Pending
}

/// One `run` waiting on the signal; leaving it removes its waker.
struct Waiter<'sig> {
    signal: &'sig Signal,
    key: u64,
}

impl<'sig> Waiter<'sig> {
    fn on(signal: &'sig Signal) -> Self {
        let key = signal.next_waiter.fetch_add(1, Ordering::Relaxed);
        Self { signal, key }
    }
}

impl Drop for Waiter<'_> {
    fn drop(&mut self) {
        self.signal.forget(self.key);
    }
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
        (left == Some(0))
            .then(|| state.entries.remove(scope))
            .into_iter()
            .for_each(drop);
        drop(state);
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
        let waiter = Waiter::on(&self.cancelled);
        let mut work = pin!(work);
        poll_fn(|context| step(&waiter, work.as_mut(), context)).await
    }
}

/// One poll of the work, unless the scope was cancelled: the cancel comes first.
fn step<T>(
    waiter: &Waiter<'_>,
    work: Pin<&mut impl Future<Output = T>>,
    context: &mut Context<'_>,
) -> Poll<Result<T, Cancelled>> {
    match waiter.signal.poll(waiter.key, context.waker()) {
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
mod tests;
