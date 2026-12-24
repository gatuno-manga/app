//! `UniFFI` bindings of the `recovery` module of the app crate (#552): the value of the "shell
//! clean-up pending" field and the one command that acknowledges it. Both are read and done by
//! the app crate; this file holds no logic. No variant or field is named like a Kotlin standard
//! type (`List`, `Map`, `Set`, `Result`, `Error`): the generated code would shadow it.

use gatuno_app::bootstrap::ShellCleanup;
use gatuno_app::recovery;
use gatuno_core::ErrorCode;

use crate::app::App;

/// Whether the shell still has to clean up after a server change (#573).
#[uniffi::remote(Enum)]
pub enum ShellCleanup {
    /// Nothing to do.
    None,
    /// The shell has not acknowledged its clean-up yet.
    Pending,
}

/// Why the acknowledge failed. Both fields are then still set, and the next start offers the
/// clean-up again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum AcknowledgeError {
    /// The bootstrap file could not be rewritten.
    #[error("could not save")]
    CouldNotSave,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for AcknowledgeError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<recovery::AcknowledgeError> for AcknowledgeError {
    fn from(error: recovery::AcknowledgeError) -> Self {
        match error {
            recovery::AcknowledgeError::CouldNotSave => Self::CouldNotSave,
        }
    }
}

#[uniffi::export]
impl App {
    /// The "shell clean-up pending" value this process started with.
    ///
    /// # Errors
    ///
    /// The code of the gate.
    pub fn shell_cleanup(&self) -> Result<ShellCleanup, ErrorCode> {
        let gate = self.gate();
        gate.enter()?;
        Ok(self.cleanup_handle().pending())
    }

    /// Clears the "shell clean-up pending" and landing fields in one rewrite of the bootstrap
    /// file. It changes the file only.
    ///
    /// # Errors
    ///
    /// The typed failure, or the code of the gate.
    pub async fn acknowledge_shell_cleanup(&self) -> Result<(), AcknowledgeError> {
        let cleanup = self.cleanup_handle();
        let gate = self.gate().clone();
        gate.run(acknowledge(cleanup)).await
    }
}

#[expect(
    clippy::unused_async,
    reason = "Gate::run takes a future; the rewrite is one small local file write"
)]
async fn acknowledge(cleanup: recovery::Cleanup) -> Result<(), AcknowledgeError> {
    cleanup.acknowledge().map_err(AcknowledgeError::from)
}

#[cfg(test)]
mod tests {
    use gatuno_app::recovery::AcknowledgeError as Source;

    use super::AcknowledgeError;

    #[test]
    fn the_failure_of_the_crate_has_its_own_case() {
        assert_eq!(
            AcknowledgeError::from(Source::CouldNotSave),
            AcknowledgeError::CouldNotSave
        );
    }
}
