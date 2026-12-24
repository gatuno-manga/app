//! The watch handle the watchable values of this crate are read through.
//!
//! It wraps `tokio::sync::watch` so the tokio type is not part of the public API (decided in
//! #370; the same shape as the handles of the other crates). Every write to a record bumps one
//! revision; a handle reads its value again when the revision moves, and answers only when the
//! value is not the one it last gave.

use std::fmt;
use std::sync::Arc;

use tokio::sync::watch;

/// How a handle reads its value; `None` when the store could not answer.
pub(super) type Reader<T> = Arc<dyn Fn() -> Option<T> + Send + Sync>;

/// A watchable value: the current one at any time, and the next one when it changes.
#[derive(Clone)]
pub struct Watch<T> {
    revision: watch::Receiver<u64>,
    read: Reader<T>,
    seen: T,
}

impl<T> fmt::Debug for Watch<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Watch").finish_non_exhaustive()
    }
}

impl<T: Clone + PartialEq + Send + Sync + Default> Watch<T> {
    pub(super) fn new(revision: watch::Receiver<u64>, read: Reader<T>) -> Self {
        let seen = read().unwrap_or_default();
        Self {
            revision,
            read,
            seen,
        }
    }

    /// The current value; the last one read when the store cannot answer.
    #[must_use]
    pub fn current(&self) -> T {
        (self.read)().unwrap_or_else(|| self.seen.clone())
    }

    /// Waits for the next change and returns the value then. `None` when the object is gone.
    pub async fn changed(&mut self) -> Option<T> {
        let value = next(&mut self.revision, &self.read, &self.seen).await?;
        self.seen.clone_from(&value);
        Some(value)
    }
}

/// Waits until the value read differs from `seen`.
async fn next<T: PartialEq + Send + Sync>(
    revision: &mut watch::Receiver<u64>,
    read: &Reader<T>,
    seen: &T,
) -> Option<T> {
    let mut found = None;
    while found.is_none() {
        revision.changed().await.ok()?;
        found = read().filter(|value| value != seen);
    }
    found
}
