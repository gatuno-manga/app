//! The typed failure of the crate. No message crosses the FFI: a caller maps the variant.

/// The store could not read or change the progress rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the progress store failed")]
pub struct ProgressError;
