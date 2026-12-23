//! The bridge from a watchable value of a crate to a listener Kotlin implements (#381).
//!
//! `UniFFI` 0.33 has no stream type (ADR 0002, "Events"), so a value that changes crosses as a
//! `subscribe(listener)` export that answers a [`Subscription`]. Kotlin wraps the pair in a
//! `Flow` (`watchFlow` in `android-native/core`). A crate's file implements [`Watched`] for its
//! watch handle and [`Listener`] for the interface it exports, and calls
//! [`Gate::subscribe`](crate::gate::Gate::subscribe); nothing here changes for a new value.
//!
//! What a listener can rely on:
//!
//! - The first call is the current value, also when it last changed long before.
//! - Calls come one at a time, in order, on a worker thread of the runtime of `Core`, never on
//!   the thread that subscribed. No lock of the bridge or of the watched value is held during a
//!   call, so a call may cancel its own subscription.
//! - Whoever sets the value never waits for a listener. A listener that is slow misses the
//!   values in between and always gets the last one. An equal value can arrive twice in a row,
//!   when the value changes while the subscription starts.
//! - `closed` is the last call, made once when the value is gone for good: its owner was
//!   dropped, or the runtime of `Core` stopped. The watched value is released before it. A
//!   subscription made after the runtime stopped is told `closed` at once, inside the
//!   subscribing call: the one call on the subscriber's thread.
//! - A cancellation stops the calls, with no `closed`. It takes no lock, so that it never waits
//!   and a call may cancel its own subscription; the price is that one call the task was
//!   already starting when `cancel` ran (a value or `closed`) may still arrive after `cancel`
//!   returned. No second one does. A listener therefore accepts one late call: the sink of
//!   `watchFlow` drops it (`aCallThatComesAfterTheCollectorStoppedIsDropped`).
//! - A call that fails (the foreign side threw) is logged and the next value is told all the
//!   same. A call that panics ends the subscription and releases the value, with no `closed`.
//!
//! What the bridge asks of a listener: return at once (hand the value on, do not work or wait
//! in the call, since it holds a worker of the runtime meanwhile) and never call the accessor
//! of `Core`.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::runtime::Handle;
use tokio::task::AbortHandle;

/// A value of a crate that can be watched: the shape of the `Watch<T>` handle of #370.
pub trait Watched: Send + 'static {
    /// The value, as the crate declares it.
    type Value: Send + 'static;

    /// The current value.
    fn current(&self) -> Self::Value;

    /// Waits for the next change and answers the value then; `None` when the owner is gone.
    fn changed(&mut self) -> impl Future<Output = Option<Self::Value>> + Send;
}

/// Who is told the values: an exported listener interface, behind the adapter of its file.
pub trait Listener: Send + 'static {
    /// The value, as the crate declares it. The adapter converts it to what crosses.
    type Value: Send + 'static;

    /// Hands one value over.
    ///
    /// # Errors
    ///
    /// [`ListenerFailure`] when the foreign side threw.
    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure>;

    /// Tells that no value follows.
    ///
    /// # Errors
    ///
    /// [`ListenerFailure`] when the foreign side threw.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// A listener call that threw on the foreign side. The methods of an exported listener declare
/// it so that `UniFFI` answers an error instead of panicking in the runtime of `Core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ListenerFailure {
    /// The call did not return normally.
    #[error("the listener failed")]
    Failed,
}

impl From<uniffi::UnexpectedUniFFICallbackError> for ListenerFailure {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Failed
    }
}

/// One running subscription. Cancelling it, or dropping the last reference to it, releases the
/// watched value.
#[derive(Debug, uniffi::Object)]
pub struct Subscription {
    cancelled: Arc<AtomicBool>,
    task: AbortHandle,
}

#[uniffi::export]
impl Subscription {
    /// Stops the subscription. It never waits, not even for a listener call in flight. At most
    /// one call that was already being started may still reach the listener after it returns;
    /// the watched value is released as soon as the runtime of `Core` has dropped the task.
    /// Calling it again does nothing.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.task.abort();
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.cancel();
    }
}

/// The listener of one subscription, and whether its subscriber left.
struct Delivery<L: Listener> {
    listener: L,
    cancelled: Arc<AtomicBool>,
}

fn left<L: Listener>(delivery: &Delivery<L>) -> bool {
    delivery.cancelled.load(Ordering::Acquire)
}

/// Notes a listener call that failed. It can only be a bug of the foreign listener, which is
/// told the next value all the same. Neither the value nor the exception is logged.
fn note(call: &'static str, outcome: Result<(), ListenerFailure>) {
    if outcome.is_err() {
        warn(call);
    }
}

/// On its own, because the macro alone reaches the complexity limit of a function.
fn warn(call: &'static str) {
    tracing::warn!(call, "a listener of a watched value failed");
}

/// Hands one value over, unless the subscriber left.
fn tell<L: Listener>(delivery: &Delivery<L>, value: L::Value) {
    if !left(delivery) {
        note("value", delivery.listener.value(value));
    }
}

/// Tells that no value follows, unless the subscriber left or a listener call is unwinding.
fn close<L: Listener>(delivery: &Delivery<L>) {
    // A listener that panicked in a call is not called again while that panic unwinds: a
    // second panic there would abort the process.
    if !left(delivery) && !std::thread::panicking() {
        note("closed", delivery.listener.closed());
    }
}

/// Runs when the task ends or is dropped with the runtime, so both tell the listener.
impl<L: Listener> Drop for Delivery<L> {
    fn drop(&mut self) {
        close(self);
    }
}

/// What the task of one subscription owns. The fields are dropped in this order, so the watched
/// value is released before the listener is told `closed` or dropped.
struct Running<W: Watched, L: Listener> {
    watched: W,
    delivery: Delivery<L>,
}

/// The current value, then each value `changed` answers. The value is cloned out of the watch
/// before the listener is called, so no lock is held across a call.
async fn forward<W, L>(mut running: Running<W, L>)
where
    W: Watched,
    L: Listener<Value = W::Value>,
{
    tell(&running.delivery, running.watched.current());
    while let Some(value) = running.watched.changed().await {
        tell(&running.delivery, value);
    }
}

/// Starts telling `listener` the values of `watched` on `runtime`.
pub(crate) fn subscribe<W, L>(runtime: &Handle, watched: W, listener: L) -> Arc<Subscription>
where
    W: Watched,
    L: Listener<Value = W::Value>,
{
    let cancelled = Arc::new(AtomicBool::new(false));
    let delivery = Delivery {
        listener,
        cancelled: Arc::clone(&cancelled),
    };
    let running = Running { watched, delivery };
    let task = runtime.spawn(forward(running)).abort_handle();
    Arc::new(Subscription { cancelled, task })
}
