//! What the page asks of the downloads, the cached books, the session and the client.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_core::{BookId, RequestScope, UserId};
use gatuno_downloads::{ByteCount, Intent, Request};

use crate::domain::page::{Item, Link};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The records could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unreadable;

/// An action on its way to be carried out.
#[derive(Debug)]
pub struct Order {
    /// The session it was asked in: it touches no download of another user.
    pub scope: RequestScope,
    /// What is asked.
    pub asked: Request,
    /// The book; none for every book.
    pub book: Option<BookId>,
    /// Its place among what was asked before and after it.
    pub intent: Intent,
}

/// The downloads of the user, and the actions on them.
pub trait Shelf: Send + Sync + fmt::Debug {
    /// The session now. It may wait for a store, so it is never asked on the main thread.
    fn scope(&self) -> RequestScope;

    /// The user now, from memory.
    fn user(&self) -> Option<UserId>;

    /// Whether the server answers, from memory.
    fn link(&self) -> Link;

    /// What the user of `scope` has of each book with a download, the newest first. It reads the
    /// store.
    ///
    /// # Errors
    /// [`Unreadable`] when the store could not answer.
    fn items(&self, scope: &RequestScope) -> Result<Vec<Item>, Unreadable>;

    /// The free space where the downloads are. It reads the disk.
    fn free(&self) -> Option<ByteCount>;

    /// Notes an action at the moment it is asked for, in memory.
    fn begin(&self, asked: Request, book: Option<&BookId>) -> Intent;

    /// Carries an order out, and answers how many chapters it could not change.
    fn apply(&self, order: Order) -> PortFuture<'_, u32>;
}

/// Why the page is read again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// A record changed: it happens for every file, so the page takes its time.
    Records,
    /// Another user, or the server came or went: the page shows it at once.
    Surroundings,
}

/// A running watch.
pub trait Wake: Send + fmt::Debug {
    /// Waits for the next change; `None` when every source is gone.
    fn changed(&mut self) -> PortFuture<'_, Option<Cause>>;
}

/// A watch of the sources.
pub type Watcher = Box<dyn Wake>;

/// What changes the page.
pub trait Changes: Send + Sync + fmt::Debug {
    /// A watch from now on.
    fn watch(&self) -> Watcher;
}
