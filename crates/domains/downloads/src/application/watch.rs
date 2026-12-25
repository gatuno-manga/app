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

/// Wakes at every write, whatever it changed: for a caller that reads the values by itself.
///
/// A [`Watch`] tells of a value that differs from the one it last gave. A caller that reads the
/// store on its own can have seen another value in between, and would not be told of the change
/// back.
#[derive(Debug, Clone)]
pub struct Changes(watch::Receiver<u64>);

impl Changes {
    pub(super) const fn new(revision: watch::Receiver<u64>) -> Self {
        Self(revision)
    }

    /// Waits for a write after the last one told. `None` when the object is gone.
    pub async fn changed(&mut self) -> Option<()> {
        self.0.changed().await.ok()
    }
}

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

    /// Reads the value again for a reason that is no write to a record, such as another user of the
    /// session, and returns it. The next [`Watch::changed`] is a change from this value: a caller
    /// that hands out [`Watch::current`] instead loses the change back to the value it gave
    /// before (#762).
    pub fn refresh(&mut self) -> T {
        self.seen = self.current();
        self.seen.clone()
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use tokio::runtime::Builder;

    use super::{Arc, Reader, Watch, watch};

    #[test]
    fn a_change_back_to_the_value_given_before_a_refresh_is_told() {
        let value = Arc::new(AtomicU32::new(1));
        let source = Arc::clone(&value);
        let read: Reader<u32> = Arc::new(move || Some(source.load(Ordering::SeqCst)));
        let revision = watch::Sender::new(0);
        let mut watched = Watch::new(revision.subscribe(), read);

        value.store(0, Ordering::SeqCst);
        assert_eq!(watched.refresh(), 0);
        value.store(1, Ordering::SeqCst);
        revision.send_modify(|count| *count += 1);
        drop(revision);

        let runtime = Builder::new_current_thread().build().ok();
        let told = runtime.map(|runtime| runtime.block_on(watched.changed()));
        assert_eq!(told, Some(Some(1)));
    }
}
