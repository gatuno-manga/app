//! The TLS client configuration of the broker connection. Trust is the platform verifier and
//! nothing else (#331 decisions 9 and 35): the hostname and every other check run, and no
//! public item takes a root certificate or a verifier. The one exception is compiled only with
//! the `test-roots` feature.
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

use std::sync::Arc;

use rumqttc::tokio_rustls::rustls::ClientConfig;
use rumqttc::tokio_rustls::rustls::crypto::CryptoProvider;
use rumqttc::tokio_rustls::rustls::crypto::aws_lc_rs::default_provider;
use rustls_platform_verifier::BuilderVerifierExt as _;

use crate::outcome::BuildError;

/// The configuration every TLS connect of this client uses.
#[derive(Debug, Clone)]
pub(super) struct Trust {
    config: Arc<ClientConfig>,
}

impl Trust {
    /// The platform verifier, with the provider and the protocol versions reqwest uses.
    pub(super) fn platform() -> Result<Self, BuildError> {
        let builder = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(|_| BuildError)?;
        let config = builder
            .with_platform_verifier()
            .map_err(|_| BuildError)?
            .with_no_client_auth();
        Ok(Self::over(config))
    }

    /// [`Trust::platform`] whose verifier also trusts `roots` (PEM), beside the platform's. It
    /// is the only place a root certificate enters, and only the `test-roots` feature compiles
    /// it.
    #[cfg(feature = "test-roots")]
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place a root certificate enters, compiled for TLS tests only (#378)"
    )]
    pub(super) fn trusting(roots: &[&str]) -> Result<Self, BuildError> {
        let roots = roots
            .iter()
            .map(|pem| root_of(pem))
            .collect::<Result<Vec<_>, _>>()?;
        let verifier = rustls_platform_verifier::Verifier::new_with_extra_roots(roots, provider())
            .map_err(|_| BuildError)?;
        let builder = ClientConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .map_err(|_| BuildError)?;
        let config = builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        Ok(Self::over(config))
    }

    fn over(config: ClientConfig) -> Self {
        Self {
            config: Arc::new(config),
        }
    }

    pub(super) fn config(&self) -> Arc<ClientConfig> {
        Arc::clone(&self.config)
    }
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(default_provider())
}

/// One root from PEM. A text that is not exactly one certificate is refused.
#[cfg(feature = "test-roots")]
fn root_of(
    pem: &str,
) -> Result<rumqttc::tokio_rustls::rustls::pki_types::CertificateDer<'static>, BuildError> {
    use rumqttc::tokio_rustls::rustls::pki_types::CertificateDer;
    use rumqttc::tokio_rustls::rustls::pki_types::pem::PemObject as _;

    let mut found = CertificateDer::pem_slice_iter(pem.as_bytes())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| BuildError)?;
    match (found.pop(), found.is_empty()) {
        (Some(root), true) => Ok(root),
        _ => Err(BuildError),
    }
}
