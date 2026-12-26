//! The one "prove the user" call of the crate.

use std::sync::Arc;

use crate::domain::{DeviceCredential, ProofOutcome, Prover};

/// Asks the user to prove who they are before a change of the lock.
#[derive(Debug, Clone)]
pub struct ProveUser {
    prover: Arc<dyn Prover>,
}

impl ProveUser {
    /// The use case over the prompt gate.
    #[must_use]
    pub const fn new(prover: Arc<dyn Prover>) -> Self {
        Self { prover }
    }

    /// Runs one proof. Only [`ProofOutcome::Success`] proves the user.
    pub async fn run(&self, credential: DeviceCredential) -> ProofOutcome {
        self.prover.prove(credential).await
    }
}
