//! The port of the crate. `adapters` implements it over the store.

use std::fmt;

use gatuno_core::{BookId, ChapterId};

use crate::domain::error::{ProgressError, WriteError};
use crate::domain::position::PositionStore;
use crate::domain::progress::{ChapterProgress, ChapterRef, ReadMark, Save};
use crate::domain::pull::Pull;
use crate::domain::scope::Scope;
use crate::domain::user::UserKey;

/// The local progress rows and read marks. Every call is local: none reaches the server.
pub trait ProgressStore: PositionStore + Send + Sync + fmt::Debug {
    /// Applies the save rules to the row of (scope's user, chapter) and stores the result in one
    /// transaction with the check of the scope: the revision rises and the row is unsynced.
    ///
    /// # Errors
    /// [`WriteError::Stale`] when the scope is older than the session's, with nothing stored;
    /// [`WriteError::Store`] when the store failed.
    fn save(&self, scope: &Scope, save: &Save) -> Result<ChapterProgress, WriteError>;

    /// Stores `save` as [`ProgressStore::save`] does when the scope's user has no row for the
    /// chapter, and nothing when there is one: the check and the write are one transaction.
    /// `None` when a row was there.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn open(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError>;

    /// Stores `save` when the scope's user has no row of their own for the chapter, over the
    /// guest's row they read when there is one, and nothing when there is one of their own: the
    /// check and the write are one transaction. `None` when a row was there.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn take_over(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError>;

    /// The cursor the last pull of the user left; `None` before the first.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn cursor(&self, user: &UserKey) -> Result<Option<String>, ProgressError>;

    /// Stores a pull of the scope's user in one transaction with the check of the scope: merges
    /// its rows, adopts the guest's rows and read marks, and keeps its cursor unless the stored
    /// one is no longer the one it sent. Says whether a row or a mark changed.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn store_pull(&self, scope: &Scope, pulled: &Pull) -> Result<bool, WriteError>;

    /// The progress of one chapter.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn progress(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ChapterProgress>, ProgressError>;

    /// Every progress row of a book, the most recently saved first.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn book_progress(
        &self,
        user: &UserKey,
        book: &BookId,
    ) -> Result<Vec<ChapterProgress>, ProgressError>;

    /// At most `limit` books the user saved progress in, the most recent first.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn recent_books(&self, user: &UserKey, limit: usize) -> Result<Vec<BookId>, ProgressError>;

    /// Stores a read mark for (scope's user, chapter): the revision rises and the mark is
    /// unsynced. The check of the scope and the write are one transaction.
    ///
    /// # Errors
    /// [`WriteError::Stale`] when the scope is older than the session's, with nothing stored;
    /// [`WriteError::Store`] when the store failed.
    fn mark_read(&self, scope: &Scope, chapter: &ChapterRef) -> Result<ReadMark, WriteError>;

    /// The read mark of one chapter.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn read_mark(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ReadMark>, ProgressError>;

    /// Every read mark of a book.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn read_marks(&self, user: &UserKey, book: &BookId) -> Result<Vec<ReadMark>, ProgressError>;

    /// Removes those of `marks` that the store holds as they are given and that the server has: a
    /// mark made again meanwhile stays. How many were removed. The check of the scope and the
    /// writes are one transaction.
    ///
    /// # Errors
    /// As [`ProgressStore::mark_read`].
    fn drop_sent_marks(&self, scope: &Scope, marks: &[ReadMark]) -> Result<usize, WriteError>;

    /// The progress rows waiting to be sent. A guest's rows are never queued: the list is empty.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn unsynced_progress(&self, user: &UserKey) -> Result<Vec<ChapterProgress>, ProgressError>;

    /// The read marks waiting to be sent. A guest's marks are never queued: the list is empty.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn unsynced_read_marks(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError>;
}
