//! One watchable value: the current value, and a watch handle that starts at it.

use tokio::sync::watch;

use super::watch::Watch;

/// A setting's current value. A subscriber made at any time sees the current value first.
#[derive(Debug)]
pub struct Setting<T> {
    sender: watch::Sender<T>,
}

impl<T: Clone + Send + Sync> Setting<T> {
    pub(crate) fn new(initial: T) -> Self {
        Self {
            sender: watch::Sender::new(initial),
        }
    }

    /// The current value.
    #[must_use]
    pub fn get(&self) -> T {
        self.sender.borrow().clone()
    }

    /// A watch handle whose first value is the current one.
    #[must_use]
    pub fn subscribe(&self) -> Watch<T> {
        Watch::new(self.sender.subscribe())
    }

    pub(crate) fn publish(&self, value: T) {
        self.sender.send_replace(value);
    }
}
