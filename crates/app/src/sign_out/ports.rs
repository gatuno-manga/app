//! What the sequence calls: one small port per domain, so the order of the calls is testable
//! with a recording stand-in and the real adapters ([`super::adapters`]) are thin.

use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use gatuno_session::{Credentials, SecretStoreError};

/// A boxed future, the shape the ports hand back.
pub type Boxed<'future, T> = Pin<Box<dyn Future<Output = T> + Send + 'future>>;

/// A step that did not work. The cause is logged where it happened; the sequence goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the step failed")]
pub struct StepFailed;

/// What the detach step took out of the session.
#[derive(Debug)]
pub struct Taken {
    /// The tokens the session held, for the logout call. `None` when it held none.
    pub credentials: Option<Credentials>,
    /// Whether the persisted copy is gone.
    pub cleared: Result<(), SecretStoreError>,
}

/// The session: the one step that signs out in memory, and the second try of the clear.
pub trait SessionPort: Debug + Send + Sync {
    /// Steps 1 and 2: signed out, tokens taken out, persisted copy cleared and generation
    /// bumped, in one call that waits on nothing.
    fn detach(&self) -> Taken;

    /// A second clear of every persisted session entry, after [`Taken::cleared`] failed.
    ///
    /// # Errors
    ///
    /// The secret-store error when an entry may remain.
    fn clear_again(&self) -> Result<(), SecretStoreError>;

    /// How many sign-ins have had their tokens saved, read right after [`SessionPort::detach`].
    fn saved_sign_ins(&self) -> u64;
}

/// The "clear session pending" field of the bootstrap file.
pub trait PendingPort: Debug + Send + Sync {
    /// Sets the field.
    ///
    /// # Errors
    ///
    /// [`StepFailed`] when the write failed.
    fn set(&self) -> Result<(), StepFailed>;

    /// Resets the field.
    ///
    /// # Errors
    ///
    /// [`StepFailed`] when the write failed.
    fn reset(&self) -> Result<(), StepFailed>;
}

/// The marker that says a wipe of the stored data did not finish, so the next start runs it
/// again before anything reads the data.
pub trait MarkerPort: Debug + Send + Sync {
    /// Whether the marker is set.
    fn is_set(&self) -> bool;

    /// Sets the marker.
    ///
    /// # Errors
    ///
    /// [`StepFailed`] when it could not be written.
    fn set(&self) -> Result<(), StepFailed>;

    /// Removes the marker.
    ///
    /// # Errors
    ///
    /// [`StepFailed`] when it could not be removed.
    fn clear(&self) -> Result<(), StepFailed>;
}

/// A cancel that was prepared before the generation was bumped.
pub type Stop = Box<dyn FnOnce() -> Boxed<'static, ()> + Send>;

/// A domain with work in flight under the session's scope.
///
/// The scope is read by [`Cancels::capture`], before the bump, and the returned [`Stop`] cancels
/// with that scope: a scope read after the bump is the new one and would stop nothing.
pub trait Cancels: Debug + Send + Sync {
    /// Reads the scope now and returns the call that cancels under it.
    fn capture(&self) -> Stop;
}

/// The realtime connection.
pub trait RealtimePort: Debug + Send + Sync {
    /// Disconnects; it asks nothing of the network.
    fn disconnect(&self) -> Boxed<'_, ()>;
}

/// What sign-out removes from the store: the cached profile row, and what the server filters by
/// the weight of the signed-in user (the tag and author lists, the books).
pub trait Wipes: Debug + Send + Sync {
    /// The name the log gives the wipe.
    fn name(&self) -> &'static str;

    /// Removes it.
    fn wipe(&self) -> Boxed<'_, Result<(), StepFailed>>;
}

/// The logout request.
pub trait LogoutPort: Debug + Send + Sync {
    /// Calls logout with the tokens the session held. Best effort. It never touches the session,
    /// which holds none of them any more.
    fn logout(&self, credentials: Credentials) -> Boxed<'_, Result<(), StepFailed>>;
}

/// Every port of the sequence.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The session.
    pub session: Arc<dyn SessionPort>,
    /// The field of the bootstrap file.
    pub pending: Arc<dyn PendingPort>,
    /// The domains whose work in flight is cancelled, in the order the scopes are captured.
    pub cancels: Vec<Arc<dyn Cancels>>,
    /// The realtime connection.
    pub realtime: Arc<dyn RealtimePort>,
    /// The cached profile row.
    pub profile: Arc<dyn Wipes>,
    /// The cached tag and author lists.
    pub lists: Arc<dyn Wipes>,
    /// The cached books, chapters and manifests that no download references.
    pub books: Arc<dyn Wipes>,
    /// The marker of a wipe that did not finish.
    pub wipe_marker: Arc<dyn MarkerPort>,
    /// The logout request.
    pub logout: Arc<dyn LogoutPort>,
}
