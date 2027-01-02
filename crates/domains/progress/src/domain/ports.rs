//! The port of the crate. `adapters` implements it over the store.

use std::collections::HashSet;
use std::fmt;

use gatuno_core::{BookId, ChapterId};

use crate::domain::error::{ProgressError, WriteError};
use crate::domain::history::HistoryStore;
use crate::domain::marks::MarkOutcome;
use crate::domain::position::PositionStore;
use crate::domain::progress::{ChapterProgress, ChapterRef, ReadMark, Save};
use crate::domain::pull::Pull;
use crate::domain::push::{Elsewhere, Outcome, Sent};
use crate::domain::scope::Scope;
use crate::domain::user::UserKey;

/// What one request of a run sends, read and noted down in one transaction.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prepared {
    /// The cursor to send.
    pub since: Option<String>,
    /// The rows asked for that still wait, as they are now.
    pub rows: Vec<ChapterProgress>,
    /// Every chapter that has a row waiting, sent or not.
    pub waiting: HashSet<ChapterId>,
    /// The rows whose content was noted down now, for [`ProgressStore::forget_unsent`].
    pub noted: Vec<(ChapterId, u64)>,
}

/// The answer to one request, as the store takes it: the pull and the outcome of every row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// What was pulled, and with which cursor.
    pub pull: Pull,
    /// Each row sent and what the server did with it; empty for a pull.
    pub pushed: Vec<(Sent, Outcome)>,
}

/// What storing an answer did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Applied {
    /// How many rows and marks changed.
    pub changed: usize,
    /// The guest's chapters that are the account's now and wait to be sent.
    pub adopted: Vec<ChapterId>,
    /// The chapters to send once more in this run.
    pub again: Vec<ChapterId>,
    /// Positions of the server that a reader of the chapter does not have.
    pub news: Vec<(ChapterId, Elsewhere)>,
    /// The chapters whose pushed row was accepted, or answered with the server's row.
    pub answered: HashSet<ChapterId>,
    /// The chapters whose pushed row was accepted.
    pub accepted: HashSet<ChapterId>,
}

/// The local progress rows and read marks. Every call is local: none reaches the server.
pub trait ProgressStore: HistoryStore + PositionStore + Send + Sync + fmt::Debug {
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

    /// The cursor the last pull or push of the user left; `None` before the first.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn cursor(&self, user: &UserKey) -> Result<Option<String>, ProgressError>;

    /// Reads the rows of `chapters` that wait, with the cursor, and notes down the content of
    /// each, which stays until the server answers for the chapter: a push whose answer is lost
    /// is recognised by it.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn prepare(&self, scope: &Scope, chapters: &[ChapterId]) -> Result<Prepared, WriteError>;

    /// Forgets what `prepared` noted down, for a request that did not reach the server or that
    /// it refused whole.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn forget_unsent(&self, scope: &Scope, prepared: &Prepared) -> Result<(), WriteError>;

    /// Stores an answer for the scope's user in one transaction with the check of the scope:
    /// settles every row sent, merges the rows pulled, adopts the guest's rows and read marks,
    /// and keeps the cursor unless the stored one is no longer the one sent.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn store_answer(&self, scope: &Scope, answered: &Answered) -> Result<Applied, WriteError>;

    /// The marks to send: those that wait and were not refused
    /// [`MAX_REFUSALS`](crate::domain::MAX_REFUSALS) times. Empty for a guest.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn marks_to_send(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError>;

    /// Stores what the server did with each mark, for those that are still at the revision sent.
    /// Says whether a mark changed.
    ///
    /// # Errors
    /// As [`ProgressStore::save`].
    fn store_marks(
        &self,
        scope: &Scope,
        outcomes: &[(ReadMark, MarkOutcome)],
    ) -> Result<bool, WriteError>;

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
