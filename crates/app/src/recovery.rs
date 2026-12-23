//! Startup recovery (#552).
//!
//! [`run`] is the first step of the start order. Until #552 fills it, it does nothing.

use crate::config::Config;

/// Why recovery could not finish. The marker stays, so the next start runs it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecoveryError {
    /// The device has no space left.
    #[error("storage full")]
    StorageFull,
    /// A file operation failed.
    #[error("input/output error")]
    InputOutput,
    /// The secret store refused or could not answer.
    #[error("secret store unavailable")]
    SecretStoreUnavailable,
}

/// The recovery step. A function of the config record only: it opens no database and builds no
/// crate.
///
/// # Errors
///
/// Never, until #552 fills it.
pub const fn run(_config: &Config) -> Result<(), RecoveryError> {
    Ok(())
}
