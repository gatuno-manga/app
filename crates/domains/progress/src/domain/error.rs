//! The typed failures of the crate. No message crosses the FFI: a caller maps the variant.

/// The store could not read or change the progress rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the progress store failed")]
pub struct ProgressError;

/// Why a write stored nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WriteError {
    /// The scope of the write is older than the session's: a sign-out or a user change came
    /// between the start of the operation and the write.
    #[error("the scope of the write is stale")]
    Stale,
    /// The operation was cancelled.
    #[error("the operation was cancelled")]
    Cancelled,
    /// The store failed.
    #[error(transparent)]
    Store(#[from] ProgressError),
}
