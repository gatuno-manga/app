//! The ports of the list. `adapters` implements them over `content`, `http`, `session` and
//! `store`.

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_content::{BookPage, ContentError, ListQuery, Loaded, Named, SensitiveContent};
use gatuno_core::{Ask, BookId, RequestScope, UserId};
use gatuno_progress::{Reading, UserKey};

use crate::domain::labels::LabelKind;
use crate::domain::layout::Layout;

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// A value that tells when it changes.
pub trait Watching<T>: Send + fmt::Debug {
    /// Waits for the next change and gives the value then; `None` when the source is gone.
    fn changed(&mut self) -> PortFuture<'_, Option<T>>;
}

/// A boxed [`Watching`].
pub type Watcher<T> = Box<dyn Watching<T>>;

/// The book list of `content`, network first with the cache as the offline source, already under
/// the sensitive-content rule.
pub trait Books: Send + Sync + fmt::Debug {
    /// One page of the list, going as far for an answer of the server as `ask` says.
    fn page<'port>(
        &'port self,
        query: &'port ListQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>>;

    /// A watcher of the sensitive-content value the rule follows. A change made after the call
    /// is seen by it.
    fn sensitive_content(&self) -> Watcher<SensitiveContent>;

    /// The sensitive-content value now. The call touches memory only.
    fn sensitive_content_now(&self) -> SensitiveContent;
}

/// The tag list and the author list of `content`, network first with the stored copy as the
/// offline source.
pub trait Labels: Send + Sync + fmt::Debug {
    /// The whole list.
    fn list(&self, kind: LabelKind) -> PortFuture<'_, Result<Loaded<Vec<Named>>, ContentError>>;
}

/// How far the users are in books, as `progress` knows it.
pub trait Positions: Send + Sync + fmt::Debug {
    /// The user of the session now. The call touches memory only.
    fn user(&self) -> UserKey;

    /// What the card of each of `books` says for `user`, all read at once; a book with nothing to
    /// say is not in the answer. `None` when the store could not be read.
    fn readings<'port>(
        &'port self,
        user: &'port UserKey,
        books: Vec<BookId>,
    ) -> PortFuture<'port, Option<HashMap<BookId, Reading>>>;

    /// A watcher of the saves and read marks. One made after the call is seen by it.
    fn watch(&self) -> Watcher<()>;
}

/// The stored layout could not be read or written. The adapter logs why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutError;

/// The layout choice in the store. Both calls block, so only a blocking thread makes them.
pub trait LayoutStore: Send + Sync + fmt::Debug {
    /// The stored choice, `None` when none was made on this device.
    ///
    /// # Errors
    /// [`LayoutError`] when the store could not answer.
    fn read(&self) -> Result<Option<Layout>, LayoutError>;

    /// Replaces the stored choice.
    ///
    /// # Errors
    /// [`LayoutError`] when the choice was not stored.
    fn write(&self, layout: Layout) -> Result<(), LayoutError>;
}

/// Whether the server answers: the reachability of `http`, which the crate watches itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// The server answers, or nothing has disproved it yet.
    Reachable,
    /// The server does not answer.
    Unreachable,
}

/// The reachability of the server.
pub trait ServerReach: Send + Sync + fmt::Debug {
    /// The value now. The call touches memory only.
    fn current(&self) -> Reach;

    /// A watcher of the value. A change made after the call is seen by it; changes that follow
    /// each other at once can come as the last one alone.
    fn watch(&self) -> Watcher<Reach>;

    /// The value once it is certain: a request that broke or timed out starts a check of the
    /// server, and this waits for its end. It takes no longer than one timeout.
    fn settled(&self) -> PortFuture<'_, Reach>;
}

/// The scope of the session: whose books the list holds.
pub trait Scope: Send + Sync + fmt::Debug {
    /// The (generation, user) of the session now. It can wait for a write to the secret store, so
    /// only a spawned task calls it, never a command or a constructor.
    fn current(&self) -> RequestScope;

    /// A watcher of the signed-in user (`None` for a guest), told after a sign-in, a sign-out or
    /// a change of user, and not after a refresh of the same user's tokens. A change made after
    /// the call is seen by it. The call touches memory only.
    fn watch(&self) -> Watcher<Option<UserId>>;
}
