//! The progress object.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};

use crate::domain::{
    ChapterProgress, ChapterRef, ProgressError, ProgressStore, RECENT_BOOKS_LIMIT, ReadMark, Save,
    UserKey,
};

/// The most recent books a user gets: none for the guest.
const fn limit_for(user: &UserKey) -> usize {
    if user.is_guest() {
        0
    } else {
        RECENT_BOOKS_LIMIT
    }
}

/// Reading progress and read marks, saved on this device first.
///
/// No call here reaches the server, so every one works with the server unreachable (`SYNC-O1`,
/// `READ-O6`). The caller gives the key of the user each time.
#[derive(Debug, Clone)]
pub struct Progress {
    store: Arc<dyn ProgressStore>,
}

impl Progress {
    /// The object over a store.
    #[must_use]
    pub fn new(store: Arc<dyn ProgressStore>) -> Self {
        Self { store }
    }

    /// Saves progress on open and on every page change, for a guest and a signed-in user alike:
    /// the highest page wins, completed never goes back to reading, a text chapter is completed
    /// on open and the last page of an image chapter completes it. The row is unsynced and its
    /// revision rises.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn save(&self, save: &Save) -> Result<ChapterProgress, ProgressError> {
        self.store.save(save)
    }

    /// The progress of one chapter.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn progress(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ChapterProgress>, ProgressError> {
        self.store.progress(user, chapter)
    }

    /// The chapter of the book saved most recently (`READ-C27`).
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn last_read(
        &self,
        user: &UserKey,
        book: &BookId,
    ) -> Result<Option<ChapterProgress>, ProgressError> {
        Ok(self.store.book_progress(user, book)?.into_iter().next())
    }

    /// All progress of a book, the most recently saved first (`READ-C27`).
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn book_progress(
        &self,
        user: &UserKey,
        book: &BookId,
    ) -> Result<Vec<ChapterProgress>, ProgressError> {
        self.store.book_progress(user, book)
    }

    /// Up to 10 most recent books for continue reading; as in v0.4.1 a guest has none
    /// (`READ-C27`).
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn recent_books(&self, user: &UserKey) -> Result<Vec<BookId>, ProgressError> {
        self.store.recent_books(user, limit_for(user))
    }

    /// Records a read mark. A guest's mark is kept under the guest key and never queued for
    /// sending.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn mark_read(
        &self,
        user: &UserKey,
        chapter: &ChapterRef,
    ) -> Result<ReadMark, ProgressError> {
        self.store.mark_read(user, chapter)
    }

    /// The read mark of one chapter.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn read_mark(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ReadMark>, ProgressError> {
        self.store.read_mark(user, chapter)
    }

    /// Every read mark of a book.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn read_marks(
        &self,
        user: &UserKey,
        book: &BookId,
    ) -> Result<Vec<ReadMark>, ProgressError> {
        self.store.read_marks(user, book)
    }

    /// The progress rows to send; empty for a guest.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn unsynced_progress(&self, user: &UserKey) -> Result<Vec<ChapterProgress>, ProgressError> {
        self.store.unsynced_progress(user)
    }

    /// The read marks to send; empty for a guest.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn unsynced_read_marks(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError> {
        self.store.unsynced_read_marks(user)
    }
}
