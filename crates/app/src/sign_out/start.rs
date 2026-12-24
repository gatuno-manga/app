//! The start step of the sign-out flow: honours a "clear session pending" left by the last run.

use gatuno_session::{Owner, SecretStoreError};

use super::ClearSessionPending;
use crate::bootstrap::BootstrapFile;
use crate::config::Config;

/// Why the start step failed. The field stays pending, so the next start tries again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SignOutError {
    /// The session entries could not be cleared: starting would restore the old tokens.
    #[error("secret store unavailable")]
    SecretStoreUnavailable,
    /// The entries are gone and the field could not be reset. Starting would let a later
    /// sign-in be cleared at the start after it, so the start fails and clears again.
    #[error("the clear-session-pending field could not be reset")]
    FieldNotReset,
}

/// The start step. Called by #380 before `gatuno-session` is built. With the field pending, it
/// clears the session entries of the secret store and resets the field; with none it does
/// nothing.
///
/// # Errors
///
/// [`SignOutError`]; the field stays pending.
pub fn start(pending: ClearSessionPending, config: &Config) -> Result<(), SignOutError> {
    match pending {
        ClearSessionPending::None => Ok(()),
        ClearSessionPending::Pending => finish(config),
    }
}

fn finish(config: &Config) -> Result<(), SignOutError> {
    config
        .secret_store
        .clear_owner(Owner::Session)
        .map_err(refused)?;
    BootstrapFile::new(config)
        .reset_clear_session_pending()
        .map_err(|_| SignOutError::FieldNotReset)
}

fn refused(error: SecretStoreError) -> SignOutError {
    tracing::warn!(?error, "the pending session clear failed at start");
    SignOutError::SecretStoreUnavailable
}
