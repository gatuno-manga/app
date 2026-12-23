use std::net::{IpAddr, Ipv4Addr};

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, Issuer, KeyPair, SanType,
};

use crate::TestkitError;

/// A throwaway CA and a server certificate signed by it, as PEM strings.
///
/// The server certificate is valid for `localhost` and `127.0.0.1`. [`TestCa::issue`] signs one
/// for another host name.
#[derive(Debug)]
pub struct TestCa {
    authority: String,
    issuer: Issuer<'static, KeyPair>,
    server: IssuedCertificate,
}

/// A server certificate a [`TestCa`] signed, and its private key.
#[derive(Debug, Clone)]
pub struct IssuedCertificate {
    cert_pem: String,
    key_pem: String,
    cert_der: Vec<u8>,
    key_der: Vec<u8>,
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
        let authority = ca_params.self_signed(&ca_key)?.pem();
        let issuer = Issuer::new(ca_params, ca_key);
        let names = vec![
            SanType::DnsName("localhost".try_into()?),
            SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        ];
        let server = sign(&issuer, "Gatuno test broker", names)?;
        Ok(Self {
            authority,
            issuer,
            server,
        })
    }

    /// Signs a server certificate valid for `host` only: an IP address, or else a DNS name.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::Certificate`] when `host` is neither, or when key or certificate
    /// generation fails.
    pub fn issue(&self, host: &str) -> Result<IssuedCertificate, TestkitError> {
        let subject = match host.parse::<IpAddr>() {
            Ok(address) => SanType::IpAddress(address),
            Err(_) => SanType::DnsName(host.try_into()?),
        };
        sign(&self.issuer, "Gatuno test server", vec![subject])
    }

    /// The CA certificate clients must trust.
    #[must_use]
    pub fn ca_pem(&self) -> &str {
        &self.authority
    }

    /// The server certificate chain leaf.
    #[must_use]
    pub fn server_cert_pem(&self) -> &str {
        self.server.cert_pem()
    }

    /// The server private key.
    #[must_use]
    pub fn server_key_pem(&self) -> &str {
        self.server.key_pem()
    }
}

impl IssuedCertificate {
    /// The certificate, as PEM.
    #[must_use]
    pub fn cert_pem(&self) -> &str {
        &self.cert_pem
    }

    /// The private key, as PEM (PKCS#8).
    #[must_use]
    pub fn key_pem(&self) -> &str {
        &self.key_pem
    }

    /// The certificate, as DER.
    pub(crate) fn cert_der(&self) -> &[u8] {
        &self.cert_der
    }

    /// The private key, as PKCS#8 DER.
    pub(crate) fn key_der(&self) -> &[u8] {
        &self.key_der
    }
}

fn sign(
    issuer: &Issuer<'static, KeyPair>,
    common_name: &str,
    names: Vec<SanType>,
) -> Result<IssuedCertificate, TestkitError> {
    let mut params = CertificateParams::new(Vec::new())?;
    params.distinguished_name = name(common_name);
    params.subject_alt_names = names;
    let key = KeyPair::generate()?;
    let cert = params.signed_by(&key, issuer)?;
    Ok(IssuedCertificate {
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
        cert_der: cert.der().to_vec(),
        key_der: key.serialize_der(),
    })
}

fn name(common_name: &str) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    name.push(DnType::CommonName, common_name);
    name
}
