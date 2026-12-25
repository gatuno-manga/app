//! The ports of the list. `adapters` implements them over `content` and `session`.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_content::{BookPage, ContentError, ListQuery, Loaded, SensitiveContent};
use gatuno_core::{RequestScope, UserId};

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
    /// One page of the list.
    fn page<'port>(
        &'port self,
        query: &'port ListQuery,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>>;

    /// A watcher of the sensitive-content value the rule follows. A change made after the call
    /// is seen by it.
    fn sensitive_content(&self) -> Watcher<SensitiveContent>;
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
