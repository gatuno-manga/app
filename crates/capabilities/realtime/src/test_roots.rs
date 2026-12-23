//! The constructor that takes root certificates, for TLS tests (#378, #562, #331 decision 35).
//! Compiled only with the `test-roots` feature, which no manifest enables: the release check
//! (`just rust-feature-guard`) fails when the release build of `gatuno-ffi` resolves it. It is
//! not a trust hook: there is no runtime switch, no setter and no field of [`Config`].

use crate::client::{Config, Realtime};
use crate::connector::Connector;
use crate::outcome::BuildError;
use crate::tls::Trust;

impl Realtime {
    /// [`Realtime::build`] whose verifier also trusts `roots`, each one certificate as PEM,
    /// beside the roots of the platform. The hostname and every other check of the verifier
    /// still run.
    ///
    /// # Errors
    /// [`BuildError`] when a root is not exactly one certificate or the TLS client cannot be
    /// set up.
    pub fn build_with_roots(config: Config, roots: &[&str]) -> Result<Self, BuildError> {
        Ok(Self::over(
            config,
            Connector::Network(Trust::trusting(roots)?),
        ))
    }
}
