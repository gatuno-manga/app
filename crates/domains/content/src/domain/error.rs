//! The typed failures of the crate. No message crosses the FFI: a caller maps each variant.

use std::time::Duration;

use gatuno_core::ErrorCode;

/// Why books were not returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ContentError {
    /// The server is away and this device has nothing to answer from: the typed
    /// offline miss (`BOOK-O4`, `BOOK-O7`). It is never an empty result.
    #[error("offline and nothing is cached")]
    Offline,
    /// The request failed with a shared code, for example [`ErrorCode::NotFound`] for a book the
    /// server does not have.
    #[error("the books request failed: {0}")]
    Failed(ErrorCode),
}

/// The store could not read or change the cached books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the books cache failed")]
pub struct CacheError;

/// Why one attempt to fetch the manifest of a chapter from the server gave none. The caller of
/// a download decides what to retry, so the attempt does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ManifestFailure {
    /// The server cannot be reached.
    #[error("the server cannot be reached")]
    Offline,
    /// The request timed out, or the connection broke after it opened.
    #[error("the request timed out")]
    TimedOut,
    /// The server answered "too many requests" (429), with the wait it named. The request was sent
    /// once.
    #[error("too many requests")]
    TooMany(Option<Duration>),
    /// The server said to come back later (502, 503, 504).
    #[error("the server is busy")]
    Busy,
    /// The server has no such chapter.
    #[error("the chapter is not on the server")]
    NotFound,
    /// The session ended, or changed, while the request ran.
    #[error("the session ended")]
    SessionEnded,
    /// The request failed with a shared code.
    #[error("the manifest request failed: {0}")]
    Failed(ErrorCode),
}
