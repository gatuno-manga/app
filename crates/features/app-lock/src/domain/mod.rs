//! Domain layer of the app-lock feature: entities, value objects and ports.

mod change;
mod ports;
mod proof;
mod state;

pub use crate::domain::change::{Change, ChangeError, Proof, credential_in_force};
pub use crate::domain::ports::{Changes, DevicePort, Moment, PortFuture, Presence, Prover};
pub use crate::domain::proof::ProofOutcome;
pub use crate::domain::state::{Grace, PromptOpen, ScreenLock, State};
/// Whether the screen lock may stand in for a biometric: the value `preferences` stores and the
/// input of a proof.
pub use gatuno_preferences::DeviceCredential;
/// Whether a choice went back to its default and was not told yet, as `preferences` keeps it.
pub use gatuno_preferences::LockChoices;
/// The lock switch, as `preferences` stores it.
pub use gatuno_preferences::LockMode;
