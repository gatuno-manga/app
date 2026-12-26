//! The port over the one prompt gate of the app.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use crate::domain::{DeviceCredential, ProofOutcome};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The prompt gate of `device`, the one path from this crate to a prompt.
pub trait Prover: Send + Sync + fmt::Debug {
    /// Asks for a prompt that accepts the screen lock when `credential` allows it.
    fn prove(&self, credential: DeviceCredential) -> PortFuture<'_, ProofOutcome>;
}
