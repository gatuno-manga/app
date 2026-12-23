//! The watch handle the watchable values of this crate are read through.
//!
//! It wraps `tokio::sync::watch` so the tokio type is not part of the public API (decided in
//! #370; the same shape as the handles of `gatuno-session` and `gatuno-http`).

use tokio::sync::watch;

/// A watchable value: the current one at any time, and the next one when it changes. A late
/// subscriber sees the current value.
#[derive(Debug, Clone)]
pub struct Watch<T> {
    receiver: watch::Receiver<T>,
}

impl<T: Clone + Send + Sync> Watch<T> {
    pub(super) const fn new(receiver: watch::Receiver<T>) -> Self {
        Self { receiver }
    }

    /// The current value.
    #[must_use]
    pub fn current(&self) -> T {
        self.receiver.borrow().clone()
    }

    /// Waits for the next change and returns the value then. `None` when the account object is
    /// gone.
    pub async fn changed(&mut self) -> Option<T> {
        self.receiver.changed().await.ok()?;
        Some(self.receiver.borrow_and_update().clone())
    }
}
