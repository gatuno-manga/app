//! The progress store over the crate's tables.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_store::Database;
use gatuno_store::rusqlite::{self, Connection};

use super::rows;
use crate::domain::{
    ChapterProgress, ChapterRef, ProgressError, ProgressStore, ReadMark, Save, UserKey,
};

/// The local progress rows and read marks, in the store directory.
#[derive(Debug, Clone)]
pub struct StoredProgress {
    database: Arc<Database>,
}

impl StoredProgress {
    /// The store over an open database migrated with the crate's set.
    #[must_use]
    pub const fn new(database: Arc<Database>) -> Self {
        Self { database }
    }

    /// Runs `work` over the locked connection and maps a failure to the typed one.
    fn with<T>(
        &self,
        work: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, ProgressError> {
        let connection = self.database.connection();
        let done = work(&connection);
        drop(connection);
        done.map_err(|cause| failed(&cause))
    }
}

fn failed(cause: &rusqlite::Error) -> ProgressError {
    tracing::warn!(%cause, "the progress store failed");
    ProgressError
}

fn save_row(connection: &Connection, save: &Save) -> rusqlite::Result<ChapterProgress> {
    let transaction = connection.unchecked_transaction()?;
    let existing = rows::find(&transaction, &save.user, &save.target.chapter)?;
    let row = ChapterProgress::after(existing.as_ref(), save);
    rows::put(&transaction, &save.user, &row)?;
    transaction.commit()?;
    Ok(row)
}

fn mark_row(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterRef,
) -> rusqlite::Result<ReadMark> {
    let transaction = connection.unchecked_transaction()?;
    let existing = rows::find_mark(&transaction, user, &chapter.chapter)?;
    let mark = ReadMark::after(existing.as_ref(), chapter);
    rows::put_mark(&transaction, user, &mark)?;
    transaction.commit()?;
    Ok(mark)
}

impl ProgressStore for StoredProgress {
    fn save(&self, save: &Save) -> Result<ChapterProgress, ProgressError> {
        self.with(|connection| save_row(connection, save))
    }

    fn progress(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ChapterProgress>, ProgressError> {
        self.with(|connection| rows::find(connection, user, chapter))
    }

    fn book_progress(
        &self,
        user: &UserKey,
        book: &BookId,
    ) -> Result<Vec<ChapterProgress>, ProgressError> {
        self.with(|connection| rows::of_book(connection, user, book))
    }

    fn recent_books(&self, user: &UserKey, limit: usize) -> Result<Vec<BookId>, ProgressError> {
        self.with(|connection| rows::recent(connection, user, limit))
    }

    fn mark_read(&self, user: &UserKey, chapter: &ChapterRef) -> Result<ReadMark, ProgressError> {
        self.with(|connection| mark_row(connection, user, chapter))
    }

    fn read_mark(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ReadMark>, ProgressError> {
        self.with(|connection| rows::find_mark(connection, user, chapter))
    }

    fn read_marks(&self, user: &UserKey, book: &BookId) -> Result<Vec<ReadMark>, ProgressError> {
        self.with(|connection| rows::marks_of_book(connection, user, book))
    }

    fn unsynced_progress(&self, user: &UserKey) -> Result<Vec<ChapterProgress>, ProgressError> {
        self.with(|connection| rows::unsynced(connection, user))
    }

    fn unsynced_read_marks(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError> {
        self.with(|connection| rows::unsynced_marks(connection, user))
    }
}
