//! The progress object.

use std::future::Future;
use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use tokio::sync::watch;

use crate::application::operations::{Cancelled, Operations, Registration};
use crate::domain::{
    ChapterProgress, ChapterRef, ProgressError, ProgressStore, Pull, PullError, RECENT_BOOKS_LIMIT,
    ReadMark, Save, Scope, ScopeSource, SyncServer, UserKey, WriteError,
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
/// `READ-O6`). A write takes the scope it started in; a read takes the key of the user.
#[derive(Debug, Clone)]
pub struct Progress {
    pub(super) store: Arc<dyn ProgressStore>,
    scopes: Arc<dyn ScopeSource>,
    operations: Arc<Operations>,
    /// Counts the changes stored, for [`Changes`].
    revision: Arc<watch::Sender<u64>>,
}

/// A handle that wakes when a save, a read mark or a pull changed something through the object,
/// so a screen that shows progress reads it again. It wraps the tokio type so that it is not public API.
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
            revision: Arc::new(watch::Sender::new(0)),
        }
    }

    /// A handle that wakes when a save, a read mark or a pull changes something, by any caller of this object.
    #[must_use]
    pub fn changes(&self) -> Changes {
        Changes {
            revision: self.revision.subscribe(),
        }
    }

    fn stored<T>(&self, written: Result<T, WriteError>) -> Result<T, WriteError> {
        written.inspect(|_| self.touched())
    }

    fn touched(&self) {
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

    /// Saves the page the reader moved to, for a guest and a signed-in user alike: the newest
    /// save wins, also with a lower page, completed never goes back to reading, and the last
    /// page completes the chapter. The row is unsynced and its revision rises.
    ///
    /// # Errors
    /// [`WriteError::Stale`] when `scope` is older than the session's, with nothing stored;
    /// [`WriteError::Store`] when the store failed.
    pub fn save(&self, scope: &Scope, save: &Save) -> Result<ChapterProgress, WriteError> {
        self.stored(self.store.save(scope, save))
    }

    /// Saves the page a chapter was opened at, only when the user has no row for it: opening a
    /// chapter never replaces what is kept. `None` when a row was there and nothing was stored.
    ///
    /// # Errors
    /// As [`Progress::save`].
    pub fn open(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        let first = self.store.open(scope, save)?;
        Ok(first.inspect(|_| self.touched()))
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
        Ok(first.inspect(|_| self.touched()))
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

    /// Pulls what changed on the server since the cursor of the user, merges it and adopts the
    /// guest's rows and read marks, all in one transaction with the new cursor. A guest has
    /// nothing to pull and no request is sent.
    ///
    /// # Errors
    /// [`PullError`], with nothing stored: also [`WriteError::Cancelled`] after a cancel, and
    /// [`WriteError::Stale`] after a sign-out or a change of user.
    pub async fn pull(&self, server: &dyn SyncServer) -> Result<(), PullError> {
        pull_into(self, server).await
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

    fn live(&self) -> Result<(), WriteError> {
        (!self.is_cancelled())
            .then_some(())
            .ok_or(WriteError::Cancelled)
    }
}

/// [`Operation::pull`].
async fn pull_into(operation: &Operation, server: &dyn SyncServer) -> Result<(), PullError> {
    operation.live()?;
    let (scope, progress) = (&operation.scope, &operation.progress);
    if scope.user().is_guest() {
        return Ok(());
    }
    let since = progress.store.cursor(scope.user())?;
    let sent = server.pull(scope, since.as_deref());
    let answer = operation.run(sent).await;
    let answer = answer.map_err(|_| WriteError::Cancelled)??;
    operation.live()?;
    if progress.store.store_pull(scope, &Pull { since, answer })? {
        progress.touched();
    }
    Ok(())
}
