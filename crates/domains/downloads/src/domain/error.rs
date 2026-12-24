//! The typed failures of the crate. No message crosses the FFI: a caller maps each variant.

use gatuno_core::ErrorCode;

use crate::domain::state::Refused;

/// The store could not read or change the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the downloads store failed")]
pub struct StoreFailure;

/// Why the chapter list of a book could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CatalogError {
    /// The server cannot be reached; a whole book needs it (`DOWN-O2`).
    #[error("the chapter list needs the server")]
    NeedsConnection,
    /// The request failed with a shared code.
    #[error("the chapter list failed: {0}")]
    Failed(ErrorCode),
}

/// Why a call of [`crate::Downloads`] did not do what it was asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum DownloadError {
    /// This device never saw the chapter, so its book is not known.
    #[error("the chapter is not known")]
    UnknownChapter,
    /// The chapter has no download record.
    #[error("the chapter has no download")]
    NoDownload,
    /// A whole book was asked for and the server cannot be reached (`DOWN-O2`).
    #[error("the chapter list needs the server")]
    NeedsConnection,
    /// The chapter list of the book failed with a shared code.
    #[error("the chapter list failed: {0}")]
    Catalog(ErrorCode),
    /// The state machine refused an event of the engine.
    #[error(transparent)]
    Refused(#[from] Refused),
    /// A name is not one of the files of the chapter.
    #[error("the file is not one of the chapter")]
    UnknownFile,
    /// A plan lists the same file name twice.
    #[error("a file name is listed twice")]
    DuplicateFile,
    /// The store failed.
    #[error(transparent)]
    Store(#[from] StoreFailure),
}

impl From<CatalogError> for DownloadError {
    fn from(error: CatalogError) -> Self {
        match error {
            CatalogError::NeedsConnection => Self::NeedsConnection,
            CatalogError::Failed(code) => Self::Catalog(code),
        }
    }
}
