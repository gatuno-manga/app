//! The ports of the screen. `adapters` implements them over `account`, `session` and `http`.
//! Reading a current value and making a watcher touch memory only: the screen does both on the
//! main thread.

use std::fmt;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use gatuno_account::{ImageKind, ProfileState, UploadError};
use gatuno_core::UserId;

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

/// Whether a refresh is tried again when the server answers again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refreshed {
    /// It is not: the server answered, or the request failed on a server that could be reached.
    /// A timeout makes the server look unreachable for a moment, so trying again on every
    /// reconnection would repeat a slow request for ever.
    Settled,
    /// It is: the server could not be reached, and what is shown is saved or nothing.
    Offline,
    /// It is tried once more after a while: the server said "too many requests", and what is
    /// shown is saved (#973). No reconnection says when that is over.
    Limited,
}

/// The profile of `account`.
pub trait Profiles: Send + Sync + fmt::Debug {
    /// The profile now. It may still be the one of a user who has just left the session.
    fn current(&self) -> ProfileState;

    /// A watcher of the profile. A change that happens after it is made is seen by it.
    fn watch(&self) -> Watcher<ProfileState>;

    /// Fetches the profile of the user of the session; what comes shows through the watcher.
    fn refresh(&self) -> PortFuture<'_, Refreshed>;

    /// Uploads the file at `path` as the image `kind` of the user of the session; the profile
    /// the server answers shows through the watcher before this returns.
    fn upload<'port>(
        &'port self,
        kind: ImageKind,
        path: &'port Path,
    ) -> PortFuture<'port, Result<(), UploadError>>;
}

/// Who is signed in, as `session` knows it.
pub trait Users: Send + Sync + fmt::Debug {
    /// The user now; `None` for a guest.
    fn current(&self) -> Option<UserId>;

    /// A watcher of the user. A change that happens after it is made is seen by it.
    fn watch(&self) -> Watcher<Option<UserId>>;
}

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Reach {
    /// The server answers, or nothing has disproved it yet.
    Reachable,
    /// The server does not answer.
    Unreachable,
}

/// The reachability of the server.
pub trait ServerReach: Send + Sync + fmt::Debug {
    /// A watcher of the value. A change that happens after it is made is seen by it.
    fn watch(&self) -> Watcher<Reach>;
}
