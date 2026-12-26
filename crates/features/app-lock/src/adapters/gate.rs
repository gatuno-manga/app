//! The proof of the user, over the prompt gate of `device`.

use std::sync::Arc;

use gatuno_device::{CredentialFallback, Device, PromptOutcome};

use crate::domain::{DeviceCredential, PortFuture, ProofOutcome, Prover};

/// The port over [`Device`]. It keeps no prompt state: whether one shows is the gate's value.
#[derive(Debug, Clone)]
pub struct GateProver {
    device: Arc<Device>,
}

impl GateProver {
    /// The port over `device`.
    #[must_use]
    pub const fn new(device: Arc<Device>) -> Self {
        Self { device }
    }

    async fn ask(&self, credential: DeviceCredential) -> ProofOutcome {
        proof_of(
            self.device
                .request_new_prompt(fallback_of(credential))
                .await,
        )
    }
}

impl Prover for GateProver {
    fn prove(&self, credential: DeviceCredential) -> PortFuture<'_, ProofOutcome> {
        Box::pin(self.ask(credential))
    }
}

const fn fallback_of(credential: DeviceCredential) -> CredentialFallback {
    match credential {
        DeviceCredential::Allowed => CredentialFallback::Allowed,
        DeviceCredential::Denied => CredentialFallback::Denied,
    }
}

const fn proof_of(outcome: PromptOutcome) -> ProofOutcome {
    match outcome {
        PromptOutcome::Success => ProofOutcome::Success,
        PromptOutcome::Cancelled => ProofOutcome::Cancelled,
        PromptOutcome::LockedOut => ProofOutcome::LockedOut,
        PromptOutcome::NoScreenLock => ProofOutcome::NoScreenLock,
        PromptOutcome::NoBiometricsEnrolled => ProofOutcome::NoBiometricsEnrolled,
        PromptOutcome::NoSensor => ProofOutcome::NoSensor,
        PromptOutcome::Unavailable => ProofOutcome::Unavailable,
        PromptOutcome::Failed => ProofOutcome::Failed,
        PromptOutcome::NoUi => ProofOutcome::NoUi,
        PromptOutcome::Busy => ProofOutcome::Busy,
    }
}
