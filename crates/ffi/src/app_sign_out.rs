//! `UniFFI` bindings of the `sign_out` module of the app crate (#555): sign-out is one command
//! of the `app` object that returns the result, with no logic of its own.
//!
//! The result is a closed type and nothing of it is shown to the user. No case is named like a
//! Kotlin standard type (`List`, `Map`, `Set`, `Result`, `Error`).

use std::sync::Arc;

use gatuno_app::sign_out::{SignOut, SignOutResult};
use gatuno_core::ErrorCode;

use crate::app::App;

/// What a sign-out leaves in the secret store, declared again here so `UniFFI` implements its
/// traits for the crate's type itself; the compiler checks that the list matches.
#[uniffi::remote(Enum)]
pub enum SignOutResult {
    /// No session entry is stored.
    Cleared,
    /// The clear failed and the next start clears.
    MarkedPending,
    /// The clear failed and the field could not be set.
    MayRemain,
}

#[uniffi::export]
impl App {
    /// Signs out, from any auth state: the tokens are cleared and the generation bumped before
    /// any network teardown, then realtime, sync and the cached profile and lists are torn down
    /// and logout is called, best effort. It finishes whatever happens to its caller.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn sign_out(&self) -> Result<SignOutResult, ErrorCode> {
        let sequence = self.sign_out_handle();
        let gate = self.gate().clone();
        gate.run(run(sequence)).await
    }
}

async fn run(sequence: Arc<SignOut>) -> Result<SignOutResult, ErrorCode> {
    Ok(sequence.run().await)
}
