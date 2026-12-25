//! The covers of cached books: who keeps one, and when a book that nobody reads leaves.

use std::fmt;
use std::time::{Duration, SystemTime};

use gatuno_core::BookId;

use crate::domain::error::CacheError;

/// How long a book may go unread and unwritten before the start evicts it, the v0.4.1 value
/// (`bookRetention` of `OfflineCacheMaintenance`).
pub const BOOK_RETENTION: Duration = Duration::from_hours(90 * 24);

/// The covers of the cached books. `adapters` implements it over `images` and the store.
pub trait CoverKeeper: Send + Sync + fmt::Debug {
    /// Keeps the cover of a book, and so its row, until `owner` unpins it.
    ///
    /// # Errors
    /// [`CacheError`] when the pin could not be stored.
    fn pin(&self, book: &BookId, owner: &str) -> Result<(), CacheError>;

    /// Releases the pin of `owner`; the cover stays while another owner holds it.
    ///
    /// # Errors
    /// [`CacheError`] when the pin could not be removed.
    fn unpin(&self, book: &BookId, owner: &str) -> Result<(), CacheError>;

    /// Removes every book not read or written for [`BOOK_RETENTION`] before `now`, with its
    /// cover, unless the cover is pinned. Answers how many books left.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not list the books.
    fn evict_stale(&self, now: SystemTime) -> Result<usize, CacheError>;

    /// Removes every cached book whose cover is not pinned, with its cover, chapters and
    /// manifests, whatever its age: the cache of a user who signed out. A pinned cover (a
    /// download) keeps its book. Answers how many books left.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not list the books, or one that is not pinned may
    /// remain. The others are removed all the same.
    fn clear_unreferenced(&self) -> Result<usize, CacheError>;
}
