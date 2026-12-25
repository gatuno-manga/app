//! The ports of the crate. `adapters` implements them over the session, the HTTP client and the
//! store.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_core::{Ask, RequestScope, UserId};

use crate::domain::{BookRequest, Draft, Failure, Mark, Page, SubmitError};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The saved requests could not be read or changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the saved requests failed")]
pub struct CacheError;

/// The requests of a user, on the server and saved on this device.
///
/// Each call takes the scope its caller read when it started. What the server answers is stored,
/// and what is saved is answered, only while that scope is still the one of the session.
pub trait Requests: Send + Sync + fmt::Debug {
    /// The page `number` (from 1) of the user of `scope`, asked for at `since`. Page 1 falls back
    /// to every saved request when the server does not answer, or is known not to (see [`Ask`]).
    fn page<'port>(
        &'port self,
        scope: &'port RequestScope,
        asked: (u32, Mark, Ask),
    ) -> PortFuture<'port, Result<Page, Failure>>;

    /// Creates a request on the server. It is asked for once and never queued.
    fn create(&self, draft: Draft) -> PortFuture<'_, Result<BookRequest, SubmitError>>;

    /// Saves a request just created under `scope`, on top.
    fn save(&self, scope: &RequestScope, request: &BookRequest);

    /// Deletes the saved requests of whoever is not in the session any more.
    fn forget_departed(&self);
}

/// The session, as this crate sees it.
pub trait Accounts: Send + Sync + fmt::Debug {
    /// The generation and the user now. It can wait for a write of the secret store: call it
    /// from a task only, never from a command.
    fn scope(&self) -> RequestScope;

    /// The user now, from memory: safe on the main thread.
    fn user(&self) -> Option<UserId>;

    /// A watcher of the user. A change that happens after it is made is seen by it.
    fn watch(&self) -> Box<dyn UserChanges>;
}

/// The changes of who is signed in, one subscriber's view.
pub trait UserChanges: Send + fmt::Debug {
    /// Waits for the next change and gives the user then. It never ends once the session is
    /// gone.
    fn next(&mut self) -> PortFuture<'_, Option<UserId>>;
}

/// Whether the server answers, as this crate sees it.
pub trait Server: Send + Sync + fmt::Debug {
    /// A watcher of the server coming back. A return after it is made is seen by it.
    fn returns(&self) -> Box<dyn Returns>;
}

/// The returns of the server, one subscriber's view.
pub trait Returns: Send + fmt::Debug {
    /// Waits until the server answers again after it did not. It never ends once the client is
    /// gone.
    fn next(&mut self) -> PortFuture<'_, ()>;
}
