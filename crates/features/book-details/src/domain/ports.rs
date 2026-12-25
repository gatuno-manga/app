//! The ports of the screen. `adapters` implements them over `content`, `progress`, `downloads`
//! and the session.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_content::{Book, Chapter, ChapterPage, ChapterQuery, ContentError, Loaded};
use gatuno_core::{Ask, BookId, ChapterId};
use gatuno_downloads::State;
use gatuno_progress::{ChapterProgress, ReadMark, Scope};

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

    /// A chapter from the cache alone, with its neighbours when a response gave them.
    fn cached_chapter(&self, chapter: &ChapterId) -> Option<Chapter>;
}

/// What `progress` holds of one book for one user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reads {
    /// The rows of progress, the most recently saved first.
    pub progress: Vec<ChapterProgress>,
    /// The read marks.
    pub marks: Vec<ReadMark>,
}

/// The reading progress, read for the user of a scope.
pub trait Readings: Send + Sync + fmt::Debug {
    /// The scope of the session now.
    fn scope(&self) -> Scope;

    /// What is kept of `book` for the user of `scope`. A store that cannot answer gives nothing.
    fn of_book(&self, scope: &Scope, book: &BookId) -> Reads;
}

/// The download states of the chapters of a book.
pub trait States: Send + Sync + fmt::Debug {
    /// The state of each chapter of `book` that has a record, for the user of the session now.
    fn of_book(&self, book: &BookId) -> Vec<(ChapterId, State)>;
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
