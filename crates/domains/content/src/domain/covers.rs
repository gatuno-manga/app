//! The covers of cached books: who keeps one, and when a book that nobody reads leaves.

use std::fmt;
use std::time::{Duration, SystemTime};

use gatuno_core::{BookId, UserId};

use crate::domain::error::CacheError;

/// How long a book may go unread and unwritten before the start evicts it, the v0.4.1 value
/// (`bookRetention` of `OfflineCacheMaintenance`).
pub const BOOK_RETENTION: Duration = Duration::from_hours(90 * 24);

/// The widest cover file the app stores, in pixels.
///
/// Each book has one file, for every place that shows it: at 3x a list row needs 210 px, a home card 420, a book page 480 and a card of the
/// two-column grid about 510. Only the phone carousel, about 1170, scales it up.
pub const COVER_WIDTH: u32 = 600;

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

    /// Removes the cached books of everyone but `reader`, the user of the session (`None` is the
    /// guest), with their chapters and manifests, whatever their age: the cache of a user who
    /// left. Their covers go too; `reader` downloads one again when they need it. A cover that
    /// anybody pinned (a download) keeps the book for every user who has it. Answers how many
    /// books left.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not list the books, or one that is not pinned may
    /// remain. The others are removed all the same.
    fn clear_unreferenced(&self, reader: Option<&UserId>) -> Result<usize, CacheError>;
}
