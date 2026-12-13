//! One watchable value: the current value, and a receiver that starts at it.

use tokio::sync::watch;

/// A setting's current value. A subscriber made at any time sees the current value first.
#[derive(Debug)]
pub struct Setting<T> {
    sender: watch::Sender<T>,
}

impl<T: Clone> Setting<T> {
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

    /// A receiver whose first value is the current one.
    #[must_use]
    pub fn subscribe(&self) -> watch::Receiver<T> {
        self.sender.subscribe()
    }

    pub(crate) fn publish(&self, value: T) {
        self.sender.send_replace(value);
    }
}
