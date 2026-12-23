//! The typed failures of the crate. No message crosses the FFI: a caller maps each variant.

use gatuno_core::ErrorCode;

/// Why books were not returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ContentError {
    /// The server could not be reached and this device has nothing to answer from: the typed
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
