//! The typed error of a write.

use crate::domain::ports::{MarkError, ProtectedFailure};

/// Why a write did not happen. The previous value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PreferencesError {
    /// The settings file could not be written.
    #[error("settings file write failed")]
    FileWrite,
    /// The settings file exists but cannot be read, so a write would replace values never read.
    /// The write is refused and asked again the next time.
    #[error("settings file unreadable")]
    FileUnreadable,
    /// The protected store failed in a way that may pass; try again.
    #[error("protected value store transient failure")]
    ProtectedTransient,
    /// The key of the protected store is gone; only recover starts over.
    #[error("protected value store key gone")]
    ProtectedKeyGone,
}

impl From<ProtectedFailure> for PreferencesError {
    fn from(failure: ProtectedFailure) -> Self {
        match failure {
            ProtectedFailure::Transient => Self::ProtectedTransient,
            ProtectedFailure::KeyGone => Self::ProtectedKeyGone,
        }
    }
}

/// The mark is a file beside the settings file.
impl From<MarkError> for PreferencesError {
    fn from(_: MarkError) -> Self {
        Self::FileWrite
    }
}
