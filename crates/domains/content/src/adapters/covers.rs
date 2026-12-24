//! The covers of cached books, over `images` (called directly) and the books table.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gatuno_core::BookId;
use gatuno_images::{CoverError, Images};
use gatuno_store::Database;
use gatuno_store::rusqlite::{self, Connection};

use crate::domain::{BOOK_RETENTION, CacheError, CoverKeeper};

/// Pins live in `images`, in the store, so they survive a restart.
#[derive(Debug, Clone)]
pub struct StoredCovers {
    database: Arc<Database>,
    images: Arc<Images>,
}

impl StoredCovers {
    /// The covers over the store that holds the books and the images of `images`.
    #[must_use]
    pub const fn new(database: Arc<Database>, images: Arc<Images>) -> Self {
        Self { database, images }
    }

    /// Removes one stale book. The cover goes first: a pinned cover keeps the row, and a failed
    /// removal leaves both for the next start.
    fn evict(&self, book: &BookId, cutoff: i64) -> bool {
        match self.images.remove(book) {
            Ok(()) => self.forget(book, cutoff),
            Err(failure) => left(failure),
        }
    }

    /// Removes the row of a book that is still stale; chapters and manifests follow through
    /// their foreign keys. A book written again since the listing keeps its row.
    fn forget(&self, book: &BookId, cutoff: i64) -> bool {
        let connection = self.database.connection();
        let deleted = delete(&connection, book, cutoff);
        drop(connection);
        match deleted {
            Ok(removed) => removed,
            Err(cause) => not_removed(&cause),
        }
    }
}

/// Whether the row of the book was removed.
fn delete(connection: &Connection, book: &BookId, cutoff: i64) -> rusqlite::Result<bool> {
    let sql = "DELETE FROM content_books WHERE id = ?1 AND last_accessed_at <= ?2";
    connection
        .execute(sql, (book.as_str(), cutoff))
        .map(|rows| rows > 0)
}

/// A cover that was not removed leaves its book. A pinned one is the rule; a storage failure
/// is tried again at the next start.
fn left(failure: CoverError) -> bool {
    if failure == CoverError::Storage {
        cover_kept();
    }
    false
}

fn cover_kept() {
    tracing::warn!("a stale cover could not be removed");
}

fn not_removed(cause: &rusqlite::Error) -> bool {
    tracing::warn!(%cause, "a stale book could not be removed");
    false
}

/// The books last read or written at or before `cutoff`, in seconds.
fn stale(connection: &Connection, cutoff: i64) -> rusqlite::Result<Vec<String>> {
    let mut statement =
        connection.prepare_cached("SELECT id FROM content_books WHERE last_accessed_at <= ?1")?;
    let ids = statement.query_map([cutoff], |row| row.get::<_, String>(0))?;
    ids.collect()
}

/// A row whose id is not a book id is never evicted; it is logged without the id.
fn valid(text: &str) -> Option<BookId> {
    BookId::new(text).ok().or_else(skipped)
}

fn skipped() -> Option<BookId> {
    tracing::warn!("a stale book row has an invalid id and is skipped");
    None
}

fn seconds(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |elapsed| {
        i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
    })
}

fn storage(cause: CoverError) -> CacheError {
    tracing::warn!(%cause, "the cover pin failed");
    CacheError
}

fn listing(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the stale books could not be listed");
    CacheError
}

impl CoverKeeper for StoredCovers {
    fn pin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        self.images.pin(book, owner).map_err(storage)
    }

    fn unpin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        self.images.unpin(book, owner).map_err(storage)
    }

    fn evict_stale(&self, now: SystemTime) -> Result<usize, CacheError> {
        let retention = i64::try_from(BOOK_RETENTION.as_secs()).unwrap_or(i64::MAX);
        self.evict_through(seconds(now).saturating_sub(retention))
    }

    fn clear_unreferenced(&self) -> Result<usize, CacheError> {
        self.evict_through(i64::MAX)
    }
}

impl StoredCovers {
    /// Evicts every book last read or written at or before `cutoff` whose cover is not pinned.
    fn evict_through(&self, cutoff: i64) -> Result<usize, CacheError> {
        // The store is not held across `images`, which writes in the same one.
        let connection = self.database.connection();
        let ids = stale(&connection, cutoff);
        drop(connection);
        let ids = ids.map_err(|cause| listing(&cause))?;
        let books = ids.iter().filter_map(|text| valid(text));
        Ok(books.filter(|book| self.evict(book, cutoff)).count())
    }
}
