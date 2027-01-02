//! The ports of the screen. `adapters` implements them over `content`, `progress`, `downloads`
//! and the session.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_content::{Book, Chapter, ChapterPage, ChapterQuery, ContentError, Loaded};
use gatuno_core::{Ask, BookId, ChapterId, RequestScope};
use gatuno_downloads::{DownloadError, Intent, Listed, Request, Selection, Setting};
use gatuno_progress::{BookPosition, ChapterProgress, ReadMark, Scope};

use crate::domain::shelf::{Link, Saved};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The book and its chapters, network first with the cache as the offline source.
pub trait Library: Send + Sync + fmt::Debug {
    /// The details of a book and where they came from.
    fn book<'port>(
        &'port self,
        book: &'port BookId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>>;

    /// One page of the chapter list of a book.
    fn chapters<'port>(
        &'port self,
        query: &'port ChapterQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>>;

    /// One chapter with its status and its neighbours, and where they came from.
    fn chapter<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Loaded<Chapter>, ContentError>>;

    /// The chapters of `ids` as the server has them, asked for together; those it does not give
    /// are left out.
    fn chapters_by_ids<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Vec<Chapter>, ContentError>>;

    /// A chapter from the cache alone, with its neighbours when a response gave them.
    fn cached_chapter(&self, chapter: &ChapterId) -> Option<Chapter>;

    /// The one language the user of the session chose to see of `book`; a store that cannot
    /// answer gives none.
    fn chosen_language(&self, book: &BookId) -> Option<String>;

    /// Keeps that choice for the user of `scope`, none for every language. A store that cannot
    /// answer keeps the one it had.
    fn choose_language(&self, scope: &RequestScope, choice: (&BookId, Option<&str>));
}

/// What `progress` holds of one book for one user.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Reads {
    /// The rows of progress, the most recently saved first.
    pub progress: Vec<ChapterProgress>,
    /// The read marks.
    pub marks: Vec<ReadMark>,
    /// How far the user is in the book, as the cards say it; none with no progress.
    pub position: Option<BookPosition>,
}

/// The reading progress, read for the user of a scope.
pub trait Readings: Send + Sync + fmt::Debug {
    /// The scope of the session now.
    fn scope(&self) -> Scope;

    /// What is kept of `book` for the user of `scope`. A store that cannot answer gives nothing.
    fn of_book(&self, scope: &Scope, book: &BookId) -> Reads;

    /// Forgets `marks`, which the server had and then took back. One that was made again since it
    /// was read stays. A store that cannot answer keeps them.
    fn forget(&self, scope: &Scope, marks: &[ReadMark]);
}

/// An action on the downloads, given in the session of `scope`.
#[derive(Debug)]
pub struct Order {
    /// The session it was given in: it does nothing in another one.
    pub scope: RequestScope,
    /// What is asked. A chapter it does not fit is left as it is.
    pub asked: Request,
    /// The chapters; for a book, every one that has a download when the order is carried out.
    pub target: Selection,
    /// The mark a later delete or pause moves, noted when the action was asked for.
    pub intent: Intent,
}

/// A change of the automatic download of a book, given in the session of `scope`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// The session it was given in: it does nothing in another one.
    pub scope: RequestScope,
    /// The book.
    pub book: BookId,
    /// The value.
    pub setting: Setting,
}

/// The downloads of a book, read for the user of the session now, and the actions on them.
///
/// Every call but [`Desk::begin`] may wait for a store: none of the others is made on the main
/// thread.
pub trait Desk: Send + Sync + fmt::Debug {
    /// The scope of the session now, which the orders of a screen are held to.
    fn scope(&self) -> RequestScope;

    /// Notes that `asked` is asked for `target`, chapters of `book`: a delete or a pause stops at
    /// once what any screen asked to be queued and is not yet. It touches memory only.
    fn begin(&self, asked: (Request, &Selection), book: &BookId) -> Intent;

    /// Whether the server answers.
    fn link(&self) -> Link;

    /// The records of `book`, in queue order. A store that cannot answer gives none.
    fn records(&self, book: &BookId) -> Vec<Saved>;

    /// Whether `book` downloads its new chapters by itself (`DOWN-C14`).
    fn automatic(&self, book: &BookId) -> Setting;

    /// Every chapter of `book` the server lists, loaded or not, and whether it is ready
    /// (`DOWN-C3`).
    fn listed<'port>(
        &'port self,
        book: &'port BookId,
    ) -> PortFuture<'port, Result<Vec<Listed>, DownloadError>>;

    /// Carries `order` out, all of it for one change of the state, and answers how many chapters
    /// could not be changed; those after them are.
    fn apply(&self, order: Order) -> PortFuture<'_, u32>;

    /// Sets the automatic download. Turning it on then asks the server what exists already, so
    /// it can take long after the value is written.
    fn set_automatic(&self, change: Turn) -> PortFuture<'_, Result<(), DownloadError>>;
}

/// Why the screen woke.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A read of the join may have changed.
    Changed,
    /// The server answers again after it did not: a lookup that failed for that can succeed now.
    Reconnected,
}

/// Something that wakes when a read of the join may have changed.
pub trait Wake: Send + fmt::Debug {
    /// Waits for the next change; `None` when no source is left.
    fn changed(&mut self) -> PortFuture<'_, Option<Cause>>;
}

/// A boxed [`Wake`].
pub type Watcher = Box<dyn Wake>;

/// The sources of change: a progress save, a download change, a change of the session's scope
/// and the server answering again.
pub trait Changes: Send + Sync + fmt::Debug {
    /// A watcher for `book`. A change after it is made is seen by it.
    fn watch(&self, book: &BookId) -> Watcher;
}
