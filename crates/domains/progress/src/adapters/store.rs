//! The progress store over the crate's tables.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_store::Database;
use gatuno_store::rusqlite::{self, Connection};

use super::{answer, rows};
use crate::domain::{
    Answered, Applied, ChapterProgress, ChapterRef, MarkOutcome, Prepared, ProgressError,
    ProgressStore, ReadMark, Save, Scope, ScopeSource, UserKey, WriteError,
};

/// The local progress rows and read marks, in the store directory.
#[derive(Debug, Clone)]
pub struct StoredProgress {
    pub(super) database: Arc<Database>,
    scopes: Arc<dyn ScopeSource>,
}

impl StoredProgress {
    /// The store over an open database migrated with the crate's set; `scopes` is where a write
    /// is checked against the session.
    #[must_use]
    pub fn new(database: Arc<Database>, scopes: Arc<dyn ScopeSource>) -> Self {
        Self { database, scopes }
    }

    /// Runs `write` over the locked connection only when `scope` is still the session's, the
    /// check being made with the store locked, as the write is.
    fn write<T>(
        &self,
        scope: &Scope,
        write: impl FnOnce(&Connection, &UserKey) -> rusqlite::Result<T>,
    ) -> Result<T, WriteError> {
        let connection = self.database.connection();
        let done = scope
            .is_current(&self.scopes.current())
            .then(|| write(&connection, scope.user()));
        drop(connection);
        done.map_or(Err(WriteError::Stale), written)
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

pub(super) fn failed(cause: &rusqlite::Error) -> ProgressError {
    tracing::warn!(%cause, "the progress store failed");
    ProgressError
}

fn written<T>(result: rusqlite::Result<T>) -> Result<T, WriteError> {
    result.map_err(|cause| WriteError::Store(failed(&cause)))
}

/// Stores the row after `save`. A chapter whose row was deleted on the server has the stamp of
/// that delete as its base, which the row takes over.
fn put_save(
    connection: &Connection,
    user: &UserKey,
    (existing, save): (Option<&ChapterProgress>, &Save),
) -> rusqlite::Result<ChapterProgress> {
    let chapter = &save.target.chapter;
    let mut row = ChapterProgress::after(existing, save);
    if row.server_stamp.is_none() {
        row.server_stamp = rows::deleted_stamp(connection, user, chapter)?;
    }
    rows::forget_deleted(connection, user, chapter)?;
    rows::put(connection, user, (&row, rows::ReadAt::Now))?;
    Ok(row)
}

fn save_row(
    connection: &Connection,
    user: &UserKey,
    save: &Save,
) -> rusqlite::Result<ChapterProgress> {
    let transaction = connection.unchecked_transaction()?;
    let existing = rows::find(&transaction, user, &save.target.chapter)?;
    let row = put_save(&transaction, user, (existing.as_ref(), save))?;
    transaction.commit()?;
    Ok(row)
}

fn open_row(
    connection: &Connection,
    user: &UserKey,
    save: &Save,
) -> rusqlite::Result<Option<ChapterProgress>> {
    let transaction = connection.unchecked_transaction()?;
    if rows::find(&transaction, user, &save.target.chapter)?.is_some() {
        return Ok(None);
    }
    let row = put_save(&transaction, user, (None, save))?;
    transaction.commit()?;
    Ok(Some(row))
}

fn take_over_row(
    connection: &Connection,
    user: &UserKey,
    save: &Save,
) -> rusqlite::Result<Option<ChapterProgress>> {
    let transaction = connection.unchecked_transaction()?;
    let chapter = &save.target.chapter;
    if rows::find_own(&transaction, user, chapter)?.is_some() {
        return Ok(None);
    }
    let guest = rows::find(&transaction, user, chapter)?;
    let row = put_save(&transaction, user, (guest.as_ref(), save))?;
    transaction.commit()?;
    Ok(Some(row))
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

fn drop_sent(
    connection: &Connection,
    user: &UserKey,
    marks: &[ReadMark],
) -> rusqlite::Result<usize> {
    let transaction = connection.unchecked_transaction()?;
    let deleted = marks
        .iter()
        .map(|mark| rows::delete_sent_mark(&transaction, user, mark))
        .sum::<rusqlite::Result<usize>>()?;
    transaction.commit()?;
    Ok(deleted)
}

impl ProgressStore for StoredProgress {
    fn save(&self, scope: &Scope, save: &Save) -> Result<ChapterProgress, WriteError> {
        self.write(scope, |connection, user| save_row(connection, user, save))
    }

    fn open(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        self.write(scope, |connection, user| open_row(connection, user, save))
    }

    fn take_over(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        self.write(scope, |conn, user| take_over_row(conn, user, save))
    }

    fn cursor(&self, user: &UserKey) -> Result<Option<String>, ProgressError> {
        self.with(|connection| rows::cursor(connection, user))
    }

    fn prepare(&self, scope: &Scope, chapters: &[ChapterId]) -> Result<Prepared, WriteError> {
        self.write(scope, |conn, user| answer::prepare(conn, user, chapters))
    }

    fn forget_unsent(&self, scope: &Scope, prepared: &Prepared) -> Result<(), WriteError> {
        let forget =
            |conn: &Connection, user: &UserKey| answer::forget_unsent(conn, user, prepared);
        self.write(scope, forget)
    }

    fn store_answer(&self, scope: &Scope, answered: &Answered) -> Result<Applied, WriteError> {
        self.write(scope, |conn, user| answer::apply(conn, user, answered))
    }

    fn marks_to_send(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError> {
        self.with(|connection| rows::sendable_marks(connection, user))
    }

    fn store_marks(
        &self,
        scope: &Scope,
        outcomes: &[(ReadMark, MarkOutcome)],
    ) -> Result<bool, WriteError> {
        self.write(scope, |conn, user| answer::marks(conn, user, outcomes))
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

    fn mark_read(&self, scope: &Scope, mark: &ChapterRef) -> Result<ReadMark, WriteError> {
        self.write(scope, |conn, user| mark_row(conn, user, mark))
    }

    fn drop_sent_marks(&self, scope: &Scope, marks: &[ReadMark]) -> Result<usize, WriteError> {
        self.write(scope, |conn, user| drop_sent(conn, user, marks))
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
