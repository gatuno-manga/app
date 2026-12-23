use std::net::{IpAddr, Ipv4Addr};

use rcgen::{
    BasicConstraints, CertificateParams, DistinguishedName, DnType, IsCa, Issuer, KeyPair, SanType,
    date_time_ymd,
};

use crate::TestkitError;

/// A throwaway CA and a server certificate signed by it, as PEM strings.
///
/// Each CA has its own subject name, so a client that trusts one does not know the issuer of
/// another's certificates.
///
/// The server certificate is valid for `localhost` and `127.0.0.1`. [`TestCa::issue`] signs one
/// for another host name.
#[derive(Debug)]
pub struct TestCa {
    authority: String,
    authority_der: Vec<u8>,
    issuer: Issuer<'static, KeyPair>,
    server: IssuedCertificate,
}

/// When a certificate a [`TestCa`] issues is valid. The dates are fixed and centuries from
/// today, so no test depends on the day it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Validity {
    /// Valid now: from 1975 to 4096, the dates rcgen gives by default.
    Current,
    /// Ended: valid for the year 2000 only.
    Expired,
    /// Not started: valid from 4000 to 4096.
    NotYetValid,
}

impl Validity {
    /// The first and the last year, each taken from its 1 January.
    const fn years(self) -> (i32, i32) {
        match self {
            Self::Current => (1975, 4096),
            Self::Expired => (2000, 2001),
            Self::NotYetValid => (4000, 4096),
        }
    }
}

/// A server certificate a [`TestCa`] signed, and its private key.
#[derive(Clone)]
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
        let ca_key = KeyPair::generate()?;
        ca_params.distinguished_name = name(&format!("Gatuno test CA {}", tag_of(&ca_key)));
        let certificate = ca_params.self_signed(&ca_key)?;
        let (authority, authority_der) = (certificate.pem(), certificate.der().to_vec());
        let issuer = Issuer::new(ca_params, ca_key);
        let names = vec![
            SanType::DnsName("localhost".try_into()?),
            SanType::IpAddress(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        ];
        let server = sign(&issuer, "Gatuno test broker", (names, Validity::Current))?;
        Ok(Self {
            authority,
            authority_der,
            issuer,
            server,
        })
    }

    /// Signs a server certificate valid for `host` only: an IP address (`127.0.0.1`, `::1`,
    /// without brackets), or else a DNS name of letters, digits and hyphens in dot-separated
    /// labels.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::HostName`] when `host` is neither, and
    /// [`TestkitError::Certificate`] when key or certificate generation fails.
    pub fn issue(&self, host: &str) -> Result<IssuedCertificate, TestkitError> {
        self.issue_dated(host, Validity::Current)
    }

    /// [`TestCa::issue`] with the validity period chosen: a certificate for `host` that has
    /// expired or is not valid yet, signed like any other.
    ///
    /// # Errors
    ///
    /// The same as [`TestCa::issue`].
    pub fn issue_dated(
        &self,
        host: &str,
        validity: Validity,
    ) -> Result<IssuedCertificate, TestkitError> {
        let subject = match host.parse::<IpAddr>() {
            Ok(address) => SanType::IpAddress(address),
            Err(_) if is_dns_name(host) => SanType::DnsName(host.try_into()?),
            Err(_) => return Err(TestkitError::HostName(host.to_owned())),
        };
        sign(
            &self.issuer,
            "Gatuno test server",
            (vec![subject], validity),
        )
    }

    /// The CA certificate clients must trust.
    #[must_use]
    pub fn ca_pem(&self) -> &str {
        &self.authority
    }

    /// The CA certificate, as DER.
    pub(crate) fn ca_der(&self) -> &[u8] {
        &self.authority_der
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

/// The certificate only: the private key stays out of test logs.
impl std::fmt::Debug for IssuedCertificate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IssuedCertificate")
            .field("cert_pem", &self.cert_pem)
            .finish_non_exhaustive()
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
    (names, validity): (Vec<SanType>, Validity),
) -> Result<IssuedCertificate, TestkitError> {
    let mut params = CertificateParams::new(Vec::new())?;
    params.distinguished_name = name(common_name);
    params.subject_alt_names = names;
    let (first, last) = validity.years();
    params.not_before = date_time_ymd(first, 1, 1);
    params.not_after = date_time_ymd(last, 1, 1);
    let key = KeyPair::generate()?;
    let cert = params.signed_by(&key, issuer)?;
    Ok(IssuedCertificate {
        cert_pem: cert.pem(),
        key_pem: key.serialize_pem(),
        cert_der: cert.der().to_vec(),
        key_der: key.serialize_der(),
    })
}

/// A short name taken from the public key. Two generated CAs must not share a subject: a client
/// that trusts one would then find "its" issuer for a certificate of the other and fail on the
/// signature, where a test of an unknown root wants the issuer not to be found at all.
fn tag_of(key: &KeyPair) -> String {
    let bytes = key.public_key_raw().iter().rev().take(8);
    bytes.fold(String::new(), |tag, byte| format!("{tag}{byte:02x}"))
}

/// Whether `host` is a DNS name as a certificate holds it: at most 253 characters, in labels
/// of 1 to 63 letters, digits and hyphens that neither start nor end with a hyphen.
fn is_dns_name(host: &str) -> bool {
    host.len() <= 253 && host.split('.').all(is_dns_label)
}

fn is_dns_label(label: &str) -> bool {
    let plain = label
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
    plain && (1..=63).contains(&label.len()) && !label.starts_with('-') && !label.ends_with('-')
}

fn name(common_name: &str) -> DistinguishedName {
    let mut name = DistinguishedName::new();
    name.push(DnType::CommonName, common_name);
    name
}
