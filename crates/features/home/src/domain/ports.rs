//! The ports of the screen. `adapters` implements them over `content`, `progress`, `session`
//! and `http`; the crate keeps no copy of what they read.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_content::{ContentError, Loaded, SensitiveContent};
use gatuno_core::{Ask, BookId};
use gatuno_progress::{ProgressError, Reading, UserKey};

use crate::domain::{HomeBook, Sort};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// A value that tells when it changes.
pub trait Watching<T>: Send + fmt::Debug {
    /// The value now.
    fn current(&self) -> T;

    /// Waits for the next change and gives the value then; `None` when the source is gone.
    fn changed(&mut self) -> PortFuture<'_, Option<T>>;
}

/// A boxed [`Watching`].
pub type Watcher<T> = Box<dyn Watching<T>>;

/// Whether the server answers: the reachability of `http`, which the crate watches itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// The server answers, or nothing has disproved it yet.
    Reachable,
    /// The server does not answer.
    Unreachable,
}

/// The books of `content`, with its read-through and its sensitive-content rule.
pub trait Library: Send + Sync + fmt::Debug {
    /// The first [`crate::domain::SECTION_BOOKS`] books in `sort` order, read network first.
    /// They arrive filtered by the sensitive-content rule of `content`.
    fn books(
        &self,
        sort: Sort,
        ask: Ask,
    ) -> PortFuture<'_, Result<Loaded<Vec<HomeBook>>, ContentError>>;

    /// The saved books that [`Library::books`] would list in `sort` order, under the same rule.
    /// It asks the server nothing.
    fn saved_list(&self, sort: Sort) -> PortFuture<'_, Vec<HomeBook>>;

    /// The books of `ids` that are saved on this device, in that order, exempt from the
    /// sensitive-content rule. It asks the server nothing.
    fn saved<'port>(&'port self, ids: &'port [BookId]) -> PortFuture<'port, Vec<HomeBook>>;

    /// The books of `ids` in that order, in one request and exempt from the sensitive-content
    /// rule; the saved ones when the server does not answer. With no id nothing is asked. A book
    /// that an answer of the server leaves out is one the user may not see.
    fn by_ids<'port>(
        &'port self,
        ids: &'port [BookId],
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Vec<HomeBook>>, ContentError>>;

    /// The sensitive-content setting, which the three lists follow.
    fn watch_sensitive(&self) -> Watcher<SensitiveContent>;
}

/// The recent progress of `progress`.
pub trait Recents: Send + Sync + fmt::Debug {
    /// Up to [`crate::domain::CONTINUE_BOOKS`] books of `user`, the most recent first, a
    /// guest's from the rows of this device.
    fn recent<'port>(
        &'port self,
        user: &'port UserKey,
    ) -> PortFuture<'port, Result<Vec<BookId>, ProgressError>>;
}

/// How far the users are in books, as `progress` knows it.
pub trait Positions: Send + Sync + fmt::Debug {
    /// What the card of each of `books` says for `user`, all read at once; a book with nothing to
    /// say is not in the answer. `None` when the store could not be read.
    fn readings<'port>(
        &'port self,
        user: &'port UserKey,
        books: Vec<BookId>,
    ) -> PortFuture<'port, Option<HashMap<BookId, Reading>>>;

    /// A watcher of the saves and read marks. One made after it is made is seen by it.
    fn watch(&self) -> Watcher<()>;
}

/// Who is signed in, as `session` knows it.
pub trait Accounts: Send + Sync + fmt::Debug {
    /// The user now.
    fn current(&self) -> UserKey;

    /// A watcher of the user. A change that happens after it is made is seen by it.
    fn watch(&self) -> Watcher<UserKey>;
}

/// The reachability of the server.
pub trait ServerReach: Send + Sync + fmt::Debug {
    /// A watcher of the value. A change that happens after it is made is seen by it.
    fn watch(&self) -> Watcher<Reach>;
}
