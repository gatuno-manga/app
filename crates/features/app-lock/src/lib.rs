//! The app-lock feature crate.
//!
//! [`AppLock::prove_user`] is the one way this crate asks for a prompt: through the prompt gate
//! of `device`, which the lock state machine of the app crate uses too. The crate holds no prompt
//! and no "prompt open" value of its own.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_device::Device;

use crate::adapters::GateProver;
use crate::application::ProveUser;
use crate::domain::{DeviceCredential, ProofOutcome};

/// The app-lock feature object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct AppLock {
    prove_user: ProveUser,
}

impl AppLock {
    /// Builds the object over `device`, whose gate opens every prompt of the app.
    #[must_use]
    pub fn build(device: Arc<Device>) -> Self {
        Self {
            prove_user: ProveUser::new(Arc::new(GateProver::new(device))),
        }
    }

    /// Asks the user to prove who they are. `credential` says whether the screen lock is
    /// accepted in place of a biometric.
    ///
    /// While a prompt is open the gate opens no second one. It answers with the outcome of the
    /// open one, or with [`ProofOutcome::Busy`] when that prompt accepts the screen lock and
    /// `credential` does not. The settings page ignores a change while a prompt shows
    /// (`LOCK-C15`), so it treats `Busy` as such: it writes nothing and shows nothing.
    pub async fn prove_user(&self, credential: DeviceCredential) -> ProofOutcome {
        self.prove_user.run(credential).await
    }
}
