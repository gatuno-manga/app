//! The covers object: pinning the cover of a book, and the eviction run at start.

use std::sync::Arc;
use std::time::SystemTime;

use gatuno_core::BookId;

use crate::domain::{CacheError, CoverKeeper};

/// Pins and eviction of the cached books.
#[derive(Debug, Clone)]
pub struct Covers {
    keeper: Arc<dyn CoverKeeper>,
}

impl Covers {
    /// The object over a keeper.
    #[must_use]
    pub fn new(keeper: Arc<dyn CoverKeeper>) -> Self {
        Self { keeper }
    }

    /// Pins the cover of a book for a named owner (for example `download`). The book row is
    /// kept, whatever its age, while the cover is pinned.
    ///
    /// # Errors
    /// [`CacheError`] when the pin could not be stored.
    pub fn pin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        self.keeper.pin(book, owner)
    }

    /// Releases the pin of one owner; the cover stays pinned until every owner has.
    ///
    /// # Errors
    /// [`CacheError`] when the pin could not be removed.
    pub fn unpin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        self.keeper.unpin(book, owner)
    }

    /// The eviction of the start: books not read or written for 90 days, whose cover is not
    /// pinned, leave with their covers, chapters and manifests. `now` is given by the caller.
    /// Answers how many books were evicted.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not list the books.
    pub fn evict_stale(&self, now: SystemTime) -> Result<usize, CacheError> {
        self.keeper.evict_stale(now)
    }

    /// Removes the cached books that nothing references: no pin of any owner (a download pins
    /// its book), whatever their age, with their covers, chapters and manifests. The sign-out
    /// and a change of user call it, so the next user cannot read what the server would not
    /// have given them. Answers how many books were removed.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not list the books, or one that is not pinned may
    /// remain, so the wipe is owed. The others are removed all the same.
    pub fn clear_unreferenced(&self) -> Result<usize, CacheError> {
        self.keeper.clear_unreferenced()
    }
}
