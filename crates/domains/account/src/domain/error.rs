//! The typed failures of the crate. No message crosses the FFI: a caller maps each variant.

use gatuno_core::ErrorCode;

/// Why a profile was not refreshed. The watched profile and the cache stay as they were.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RefreshError {
    /// Nobody is signed in, or the session ended or changed user while the request ran. The
    /// answer, if one came, was dropped.
    #[error("signed out")]
    SignedOut,
    /// The request failed with a shared code. [`ErrorCode::Offline`] means the server could not
    /// be reached and no profile of this user is cached.
    #[error("the profile request failed: {0}")]
    Failed(ErrorCode),
}

/// Why an image was not uploaded (`USER-C9`, `USER-C11`). The old image stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UploadError {
    /// The file is not a PNG, a JPEG or a WebP image, by its first bytes, or the server refused
    /// its type.
    #[error("unsupported image type")]
    UnsupportedType,
    /// The file is over the limit of its kind.
    #[error("image over {limit_megabytes} MB")]
    TooLarge {
        /// The limit of the kind, in megabytes.
        limit_megabytes: u32,
    },
    /// The server refused the user.
    #[error("forbidden")]
    Forbidden,
    /// The server could not be reached, or the connection broke or timed out.
    #[error("network failure")]
    Network,
    /// Anything else: the file could not be read, or the server failed.
    #[error("unknown failure")]
    Unknown,
    /// Nobody is signed in, or the session ended or changed user while the upload ran. The
    /// server may have taken the image; it is neither shown nor cached for this session.
    #[error("signed out")]
    SignedOut,
}

/// The store could not read or change the cached profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the profile cache failed")]
pub struct CacheError;
