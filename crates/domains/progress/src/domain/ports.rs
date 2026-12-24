//! The port of the crate. `adapters` implements it over the store.

use std::fmt;

use gatuno_core::{BookId, ChapterId};

use crate::domain::error::ProgressError;
use crate::domain::progress::{ChapterProgress, ChapterRef, ReadMark, Save};
use crate::domain::user::UserKey;

/// The local progress rows and read marks. Every call is local: none reaches the server.
pub trait ProgressStore: Send + Sync + fmt::Debug {
    /// Applies the save rules to the row of (user, chapter) and stores the result in one
    /// transaction: the revision rises and the row is unsynced.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn save(&self, save: &Save) -> Result<ChapterProgress, ProgressError>;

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

    /// Stores a read mark for (user, chapter): the revision rises and the mark is unsynced.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn mark_read(&self, user: &UserKey, chapter: &ChapterRef) -> Result<ReadMark, ProgressError>;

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
