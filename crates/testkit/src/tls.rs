use std::net::{IpAddr, Ipv4Addr};

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, Issuer, KeyPair, SanType,
};

use crate::TestkitError;

/// A throwaway CA and a server certificate signed by it, as PEM strings.
///
/// The server certificate is valid for `localhost` and `127.0.0.1`.
#[derive(Debug)]
pub struct TestCa {
    authority: String,
    server_cert: String,
    server_key: String,
}

impl TestCa {
    /// Generates a fresh CA and server certificate.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::Certificate`] when key or certificate generation fails.
    pub fn generate() -> Result<Self, TestkitError> {
        let mut ca_params = CertificateParams::new(Vec::new())?;
        ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        ca_params.distinguished_name = name("Gatuno test CA");
        let ca_key = KeyPair::generate()?;
        let ca_cert = ca_params.self_signed(&ca_key)?;
        let issuer = Issuer::new(ca_params, &ca_key);

        let mut server_params = CertificateParams::new(Vec::new())?;
        server_params.distinguished_name = name("Gatuno test broker");
        server_params.subject_alt_names = vec![
            SanType::DnsName("localhost".try_into()?),
            SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        ];
        let server_key = KeyPair::generate()?;
        let server_cert = server_params.signed_by(&server_key, &issuer)?;

        Ok(Self {
            authority: ca_cert.pem(),
            server_cert: server_cert.pem(),
            server_key: server_key.serialize_pem(),
        })
    }

    /// The CA certificate clients must trust.
    #[must_use]
    pub fn ca_pem(&self) -> &str {
        &self.authority
    }

    /// The server certificate chain leaf.
    #[must_use]
    pub fn server_cert_pem(&self) -> &str {
        &self.server_cert
    }

    /// The server private key.
    #[must_use]
    pub fn server_key_pem(&self) -> &str {
        &self.server_key
    }
}

fn name(common_name: &str) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    name.push(DnType::CommonName, common_name);
    name
}
