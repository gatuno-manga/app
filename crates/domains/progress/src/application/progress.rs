//! The progress object.

use std::future::Future;
use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use tokio::sync::watch;

use crate::application::openings::Opening;
use crate::application::operations::{Cancelled, Operations, Registration};
use crate::application::triggers::Asks;
use crate::application::volatile::Volatile;
use crate::domain::{
    ChapterProgress, ChapterRef, ProgressError, ProgressStore, RECENT_BOOKS_LIMIT, ReadMark, Save,
    Scope, ScopeSource, SyncState, UserKey, WriteError,
};

/// The most recent books a user gets: none for the guest.
const fn limit_for(user: &UserKey) -> usize {
    if user.is_guest() {
        0
    } else {
        RECENT_BOOKS_LIMIT
    }
}

/// [`Progress::save`].
fn save_move(
    progress: &Progress,
    scope: &Scope,
    save: &Save,
) -> Result<ChapterProgress, WriteError> {
    // A run tells the readers under the same lock as it stores, so a move is either made before
    // the server's row is stored, or finds its reader told.
    let _telling = progress.volatile.telling();
    let openings = &progress.volatile.openings;
    let chapter = &save.target.chapter;
    let held = openings.hold(scope, chapter);
    let kept = held.then(|| progress.store.progress(scope.user(), chapter));
    if let Some(kept) = kept {
        // With no row, a delete being the news, what is answered waits for nothing: it is not
        // kept.
        let unkept = || ChapterProgress {
            sync: SyncState::Synced,
            ..ChapterProgress::after(None, save)
        };
        return Ok(kept?.unwrap_or_else(unkept));
    }
    let row = progress.stored(progress.store.save(scope, save))?;
    openings.moved(scope, chapter);
    Ok(row)
}

/// Reading progress and read marks, saved on this device first.
///
/// Only [`Operation::sync`] and [`Operation::pull`] reach the server, so every other call works
/// with it unreachable (`SYNC-O1`, `READ-O6`). A write takes the scope it started in; a read takes the key of the user.
#[derive(Debug, Clone)]
pub struct Progress {
    pub(super) store: Arc<dyn ProgressStore>,
    scopes: Arc<dyn ScopeSource>,
    operations: Arc<Operations>,
    pub(super) volatile: Arc<Volatile>,
    /// Counts the changes stored, for [`Changes`].
    revision: Arc<watch::Sender<u64>>,
    /// What the triggers of a run are asked to do.
    pub(super) asks: Arc<watch::Sender<Asks>>,
}

/// A handle that wakes when a save, a read mark or a run changed something.
///
/// A screen that shows progress then reads it again. It wraps the tokio type so that it is not
/// public API.
#[derive(Debug)]
pub struct Changes {
    revision: watch::Receiver<u64>,
}

impl Changes {
    /// Waits for the next stored change; `None` when the object is gone.
    pub async fn changed(&mut self) -> Option<()> {
        self.revision.changed().await.ok()
    }
}

impl Progress {
    /// The object over a store.
    #[must_use]
    pub fn new(store: Arc<dyn ProgressStore>, scopes: Arc<dyn ScopeSource>) -> Self {
        Self {
            store,
            scopes,
            operations: Arc::new(Operations::default()),
            volatile: Arc::new(Volatile::default()),
            revision: Arc::new(watch::Sender::new(0)),
            asks: Arc::new(watch::Sender::default()),
        }
    }

    /// A handle that wakes when a save, a read mark or a sync changes something, by any caller of this object.
    #[must_use]
    pub fn changes(&self) -> Changes {
        Changes {
            revision: self.revision.subscribe(),
        }
    }

    /// How many chapters were opened so far.
    pub(super) fn openings_asked(&self) -> u64 {
        self.asks.borrow().opened()
    }

    fn stored<T>(&self, written: Result<T, WriteError>) -> Result<T, WriteError> {
        written.inspect(|_| self.wrote())
    }

    /// Something of this device was stored: the screens wake, and a run follows.
    fn wrote(&self) {
        self.touched();
        self.asks.send_modify(Asks::save);
    }

    /// Wakes the [`Changes`].
    pub(super) fn touched(&self) {
        self.revision
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    /// The scope of the session now: the (generation, user) an operation captures when it starts.
    /// A guest has the guest key.
    #[must_use]
    pub fn scope(&self) -> Scope {
        self.scopes.current()
    }

    /// Starts an operation: reads the scope of the session and registers under it, so that
    /// [`Progress::cancel`] for that scope stops it.
    #[must_use]
    pub fn begin(&self) -> Operation {
        let scope = self.scope();
        let registration = self.operations.register(&scope);
        Operation {
            progress: self.clone(),
            scope,
            registration,
        }
    }

    /// Stops every operation registered under `scope`. It returns at once, without waiting for
    /// the network or for the operations to end; the sign-out sequence calls it in its step 3,
    /// after the generation is bumped.
    pub fn cancel(&self, scope: &Scope) {
        self.operations.cancel(scope);
    }

    /// Registers a reader of `chapter`, for as long as the [`Opening`] lives: once the server
    /// answered for the chapter before the reader's first move, or accepted a save of it, a
    /// conflict of a move of this reader is sent once more and wins. A position of the server it
    /// does not have is told to it, and until it says it has it no move of the chapter is kept.
    /// The opening of a guest who signs in meanwhile is the new user's.
    #[must_use]
    pub fn follow(&self, scope: &Scope, chapter: &ChapterId) -> Opening {
        let opening = (scope.clone(), chapter.clone());
        self.volatile.openings.open(opening, &self.asks)
    }

    /// Saves the page the reader moved to, for a guest and a signed-in user alike: the newest
    /// save wins, also with a lower page, completed never goes back to reading, and the last
    /// page completes the chapter. The row is unsynced and its revision rises.
    ///
    /// While a reader of the chapter has a position of the server to see ([`Progress::follow`]),
    /// the move is held: nothing is stored, the row there is is answered as it is, and
    /// [`Opening::seen`] says so, for the reader to save where it is then (`READ-C31`).
    ///
    /// # Errors
    /// [`WriteError::Stale`] when `scope` is older than the session's, with nothing stored;
    /// [`WriteError::Store`] when the store failed.
    pub fn save(&self, scope: &Scope, save: &Save) -> Result<ChapterProgress, WriteError> {
        // A run tells the readers under the same lock as it stores, so a move is either made
        // before the server's row is stored, or finds its reader told.
        save_move(self, scope, save)
    }

    /// Saves the page a chapter was opened at, only when the user has no row for it: opening a
    /// chapter never replaces what is kept. `None` when a row was there and nothing was stored.
    ///
    /// # Errors
    /// As [`Progress::save`].
    pub fn open(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        let first = self.store.open(scope, save)?;
        Ok(first.inspect(|_| self.wrote()))
    }

    /// Saves the page of a user who arrived while the chapter was being read (a guest signed in),
    /// only when they have no row of their own: the guest's row they read until a pull is not
    /// one, so the reading goes on over it. `None` when they have one and nothing was stored.
    ///
    /// # Errors
    /// As [`Progress::save`].
    pub fn take_over(
        &self,
        scope: &Scope,
        save: &Save,
    ) -> Result<Option<ChapterProgress>, WriteError> {
        let first = self.store.take_over(scope, save)?;
        Ok(first.inspect(|_| self.wrote()))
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
    /// [`WriteError::Stale`] when `scope` is older than the session's, with nothing stored;
    /// [`WriteError::Store`] when the store failed.
    pub fn mark_read(&self, scope: &Scope, chapter: &ChapterRef) -> Result<ReadMark, WriteError> {
        self.stored(self.store.mark_read(scope, chapter))
    }

    /// Removes the marks a later list of the server took back (`BOOK-C25`): `marks` are ones the
    /// server had when the list was asked for, as they were read then. One that waits to be sent,
    /// or that was made again meanwhile, stays.
    ///
    /// # Errors
    /// As [`Progress::mark_read`].
    pub fn drop_sent_marks(&self, scope: &Scope, marks: &[ReadMark]) -> Result<(), WriteError> {
        match self.store.drop_sent_marks(scope, marks)? {
            0 => (),
            _ => self.touched(),
        }
        Ok(())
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

/// One operation of the crate, registered under the scope it started in. Dropping it leaves
/// the registry.
#[derive(Debug)]
pub struct Operation {
    progress: Progress,
    scope: Scope,
    registration: Registration,
}

impl Operation {
    /// The scope the operation started in.
    #[must_use]
    pub const fn scope(&self) -> &Scope {
        &self.scope
    }

    /// Whether the scope was cancelled.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.registration.is_cancelled()
    }

    /// Runs `work` and drops it when the scope is cancelled, so a response that arrives later
    /// is never looked at.
    ///
    /// # Errors
    /// [`Cancelled`] when the scope was cancelled before `work` finished.
    pub async fn run<T>(&self, work: impl Future<Output = T>) -> Result<T, Cancelled> {
        self.registration.run(work).await
    }

    /// As [`Progress::save`] under the scope of the operation.
    ///
    /// # Errors
    /// [`WriteError::Cancelled`] after a cancel, with nothing stored; otherwise as
    /// [`Progress::save`].
    pub fn save(&self, save: &Save) -> Result<ChapterProgress, WriteError> {
        self.live()?;
        self.progress.save(&self.scope, save)
    }

    /// As [`Progress::open`] under the scope of the operation.
    ///
    /// # Errors
    /// [`WriteError::Cancelled`] after a cancel, with nothing stored; otherwise as
    /// [`Progress::open`].
    pub fn open(&self, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        self.live()?;
        self.progress.open(&self.scope, save)
    }

    /// As [`Progress::take_over`] under the scope of the operation.
    ///
    /// # Errors
    /// [`WriteError::Cancelled`] after a cancel, with nothing stored; otherwise as
    /// [`Progress::take_over`].
    pub fn take_over(&self, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        self.live()?;
        self.progress.take_over(&self.scope, save)
    }

    /// As [`Progress::mark_read`] under the scope of the operation.
    ///
    /// # Errors
    /// [`WriteError::Cancelled`] after a cancel, with nothing stored; otherwise as
    /// [`Progress::mark_read`].
    pub fn mark_read(&self, chapter: &ChapterRef) -> Result<ReadMark, WriteError> {
        self.live()?;
        self.progress.mark_read(&self.scope, chapter)
    }

    /// The object the operation is of.
    pub(super) const fn progress(&self) -> &Progress {
        &self.progress
    }

    pub(super) fn live(&self) -> Result<(), WriteError> {
        (!self.is_cancelled())
            .then_some(())
            .ok_or(WriteError::Cancelled)
    }
}
