//! Domain layer of the app-lock feature: entities, value objects and ports.

mod ports;
mod proof;

pub use crate::domain::ports::{PortFuture, Prover};
pub use crate::domain::proof::ProofOutcome;
/// Whether the screen lock may stand in for a biometric: the value `preferences` stores and the
/// input of a proof.
pub use gatuno_preferences::DeviceCredential;
