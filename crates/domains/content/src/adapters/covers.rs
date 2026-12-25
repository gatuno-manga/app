//! The covers of cached books, over `images` (called directly) and the books table.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gatuno_core::{BookId, UserId};
use gatuno_images::{CoverError, Images};
use gatuno_store::Database;
use gatuno_store::rusqlite::{self, Connection};

use super::owner::Owner;
use crate::domain::{BOOK_RETENTION, CacheError, CoverKeeper};

/// Which rows an eviction may remove.
#[derive(Debug, Clone, Copy)]
struct Reach<'text> {
    /// Those last read or written at or before this moment, in seconds.
    cutoff: i64,
    /// Not those of this owner.
    spared: &'text str,
}

/// No row has an empty owner, so an eviction by age spares nobody.
const NOBODY: &str = "";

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
    fn evict(&self, book: &BookId, reach: Reach<'_>) -> Result<bool, CacheError> {
        match self.images.remove(book) {
            Ok(()) => self.forget(book, reach),
            Err(failure) => left(failure),
        }
    }

    /// Removes the rows of a book that are still in reach; chapters and manifests follow
    /// through their foreign keys. A row read or
    /// written since an eviction by age listed it stays.
    fn forget(&self, book: &BookId, reach: Reach<'_>) -> Result<bool, CacheError> {
        let connection = self.database.connection();
        let deleted = delete(&connection, book, reach);
        drop(connection);
        match deleted {
            Ok(removed) => Ok(removed),
            Err(cause) => not_removed(&cause),
        }
    }
}

/// Run once for each book of a wipe, so it must not scan the table: the key starts with the
/// owner, and `content_books_id` is the index on the id alone.
const DELETE: &str = "DELETE FROM content_books \
     WHERE id = ?1 AND last_accessed_at <= ?2 AND owner <> ?3";

/// Whether a row of the book was removed.
fn delete(connection: &Connection, book: &BookId, reach: Reach<'_>) -> rusqlite::Result<bool> {
    connection
        .prepare_cached(DELETE)?
        .execute((book.as_str(), reach.cutoff, reach.spared))
        .map(|rows| rows > 0)
}

/// A cover that was not removed leaves its book. A pinned one is the rule; a storage failure
/// is tried again at the next start.
fn left(failure: CoverError) -> Result<bool, CacheError> {
    match failure {
        CoverError::Pinned => Ok(false),
        CoverError::Storage => Err(cover_kept()),
    }
}

fn cover_kept() -> CacheError {
    tracing::warn!("a stale cover could not be removed");
    CacheError
}

fn not_removed(cause: &rusqlite::Error) -> Result<bool, CacheError> {
    tracing::warn!(%cause, "a stale book could not be removed");
    Err(CacheError)
}

/// The books with rows in reach. The users of a book share its cover, so a book stays while one
/// of them, the spared one aside, has read it since the cutoff.
fn stale(connection: &Connection, reach: Reach<'_>) -> rusqlite::Result<Vec<String>> {
    let mut statement = connection.prepare_cached(
        "SELECT id FROM content_books WHERE owner <> ?2 \
         GROUP BY id HAVING MAX(last_accessed_at) <= ?1",
    )?;
    let ids = statement.query_map((reach.cutoff, reach.spared), |row| row.get::<_, String>(0))?;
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
        // A book that could not be removed is tried again at the next start.
        let tried = self.evict_all(Reach {
            cutoff: seconds(now).saturating_sub(retention),
            spared: NOBODY,
        })?;
        Ok(tried.into_iter().flatten().filter(|gone| *gone).count())
    }

    fn clear_unreferenced(&self, reader: Option<&UserId>) -> Result<usize, CacheError> {
        let reader = Owner::of(reader);
        let tried = self.evict_all(Reach {
            cutoff: i64::MAX,
            spared: reader.as_text(),
        })?;
        let removed = tried.into_iter().collect::<Result<Vec<_>, _>>()?;
        Ok(removed.into_iter().filter(|gone| *gone).count())
    }
}

impl StoredCovers {
    /// Evicts every book in reach whose cover is not pinned: for each, whether it left. One that fails does not stop the others.
    fn evict_all(&self, reach: Reach<'_>) -> Result<Vec<Result<bool, CacheError>>, CacheError> {
        // The store is not held across `images`, which writes in the same one.
        let connection = self.database.connection();
        let ids = stale(&connection, reach);
        drop(connection);
        let ids = ids.map_err(|cause| listing(&cause))?;
        let books = ids.iter().filter_map(|text| valid(text));
        Ok(books.map(|book| self.evict(&book, reach)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::super::scope_fixture::parts;
    use super::DELETE;

    #[test]
    fn a_delete_of_the_wipe_scans_no_table() {
        let (database, _session) = parts();
        let connection = database.connection();
        let mut statement = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {DELETE}"))
            .expect("statement");
        let steps = statement
            .query_map(("id", 0, "owner"), |row| row.get::<_, String>("detail"))
            .expect("plan");
        let steps: Vec<String> = steps.map(|step| step.expect("step")).collect();
        drop(statement);
        drop(connection);
        assert!(
            steps.iter().all(|step| step.starts_with("SEARCH")),
            "{steps:?}"
        );
    }
}
