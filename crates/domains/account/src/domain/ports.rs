//! The ports of the crate. `adapters` implements them over the session, the HTTP client, the
//! store and the file system.

use std::fmt;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;

use gatuno_core::{RequestScope, UserId};

use crate::domain::error::{CacheError, RefreshError, UploadError};
use crate::domain::image::{HEAD_BYTES, Upload};
use crate::domain::profile::Profile;

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// Who is signed in, and when that changes.
pub trait Identity: Send + Sync + fmt::Debug {
    /// The generation and the user of the session now. A guest has no user.
    fn scope(&self) -> RequestScope;

    /// A subscription to the changes of the auth state from now on.
    fn changes(&self) -> Box<dyn IdentityChanges>;
}

/// The changes of the auth state, one subscriber's view.
pub trait IdentityChanges: Send + fmt::Debug {
    /// Waits for the next change. Changes that pile up while nobody waits give one answer.
    /// `None` when the session is gone and no change follows.
    fn next(&mut self) -> PortFuture<'_, Option<()>>;
}

/// Where a loaded profile came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// The server answered just now.
    Server,
    /// The cache, because the server could not be reached.
    Cache,
    /// The cache, because the server said "too many requests" (#973).
    Limited,
}

/// A profile and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The profile.
    pub profile: Profile,
    /// Where it came from.
    pub origin: Origin,
}

/// What became of a profile handed to [`ProfileRepository::store`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stored {
    /// The cache holds it.
    Written,
    /// The session moved on since the request started: nothing was written.
    Stale,
}

/// The profile of the signed-in user: on the server and in the cache.
///
/// A request stores nothing: requests overlap, so its caller decides whether the answer is
/// still the newest one and then stores it.
pub trait ProfileRepository: Send + Sync + fmt::Debug {
    /// The cached profile, only when it is the profile of `user`.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn cached(&self, user: &UserId) -> Result<Option<Profile>, CacheError>;

    /// Fetches the profile of the user of `scope`; when the server cannot be reached, answers
    /// the cached profile of that user instead.
    fn refresh<'port>(
        &'port self,
        scope: &'port RequestScope,
    ) -> PortFuture<'port, Result<Loaded, RefreshError>>;

    /// Sends an image and answers the profile the server answers with.
    fn upload<'port>(
        &'port self,
        scope: &'port RequestScope,
        upload: Upload,
    ) -> PortFuture<'port, Result<Profile, UploadError>>;

    /// Caches a profile that came for `scope`, the scope its caller read when the request
    /// started. It is stored only while that scope is still the session's, and the check and the
    /// write are one step, so nothing of an older session is left in the cache.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not take it.
    fn store(&self, scope: &RequestScope, profile: &Profile) -> Result<Stored, CacheError>;

    /// Removes the cached profile of `user`, and no one else's: the row of a user who signed
    /// out or was replaced by another.
    ///
    /// # Errors
    /// [`CacheError`] when it may remain.
    fn forget(&self, user: &UserId) -> Result<(), CacheError>;

    /// Removes the cached profile, whoever it belongs to.
    ///
    /// # Errors
    /// [`CacheError`] when it may remain.
    fn clear(&self) -> Result<(), CacheError>;
}

/// What was read of a file under a size limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileRead {
    /// The whole file: it is within the limit.
    Whole(Vec<u8>),
    /// The file is over the limit. Only its first bytes were read, [`HEAD_BYTES`] at most.
    Over(Vec<u8>),
}

impl FileRead {
    /// The first bytes of the file, [`HEAD_BYTES`] at most.
    #[must_use]
    pub fn head(&self) -> &[u8] {
        let (Self::Whole(bytes) | Self::Over(bytes)) = self;
        bytes.get(..HEAD_BYTES).unwrap_or(bytes)
    }
}

/// A file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the file could not be read")]
pub struct FileUnreadable;

/// The files a screen hands over for an upload.
pub trait ImageFiles: Send + Sync + fmt::Debug {
    /// Reads the file at `path` when it holds `limit` bytes or fewer, and only its first bytes
    /// when it holds more. Only a regular file, or a link to one, is readable; the read never
    /// waits for a writer or a device.
    fn read<'port>(
        &'port self,
        path: &'port Path,
        limit: u64,
    ) -> PortFuture<'port, Result<FileRead, FileUnreadable>>;
}
