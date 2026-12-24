//! The one function every request goes through: over reqwest, or over a scripted function in
//! tests (`test-support`). The origin rule, the generation rule and the error mapping run in
//! the client, before and after it.

use std::error::Error;
use std::future::Future;
use std::pin::Pin;
#[cfg(feature = "test-support")]
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::{Bytes, BytesMut};
use http::header::CONTENT_LENGTH;
use http::{HeaderMap, Method, StatusCode};
use url::Url;

use crate::constants::{CONNECT_TIMEOUT, RECEIVE_TIMEOUT};
use crate::error::{BuildError, HttpError};
use crate::request::Timeouts;

/// One request as it goes on the wire, after the origin rule.
#[derive(Debug, Clone)]
pub struct SentRequest {
    /// The method.
    pub method: Method,
    /// The URL.
    pub url: Url,
    /// The headers, credentials included when the URL is the server origin.
    pub headers: HeaderMap,
    /// The body, if any.
    pub body: Option<Bytes>,
}

/// One response as it came off the wire. The body is not decoded.
#[derive(Debug, Clone)]
pub struct WireResponse {
    /// The status.
    pub status: StatusCode,
    /// The headers, `Content-Encoding` and `Content-Length` included.
    pub headers: HeaderMap,
    /// The body bytes as the server sent them.
    pub body: Bytes,
}

/// A response whose body is not read yet: the status and the headers, and the rest of the body
/// to take chunk by chunk. The body is not decoded.
#[derive(Debug)]
pub struct Opened {
    /// The status.
    pub status: StatusCode,
    /// The headers, `Content-Encoding` and `Content-Length` included.
    pub headers: HeaderMap,
    unread: Unread,
    wait: Duration,
}

#[derive(Debug)]
enum Unread {
    Live(reqwest::Response),
    /// A scripted body, handed over in one chunk.
    #[cfg(feature = "test-support")]
    Whole(Option<Bytes>),
}

impl Opened {
    #[cfg(feature = "test-support")]
    fn whole(wire: WireResponse, wait: Duration) -> Self {
        Self {
            status: wire.status,
            headers: wire.headers,
            unread: Unread::Whole(Some(wire.body)),
            wait,
        }
    }

    /// The status and headers as a response with no body, for what only reads them.
    #[must_use]
    pub fn head(&self) -> WireResponse {
        WireResponse {
            status: self.status,
            headers: self.headers.clone(),
            body: Bytes::new(),
        }
    }

    /// The next part of the body; `Ok(None)` at its clean end.
    ///
    /// # Errors
    /// [`TransportFailure::Transient`] when the connection breaks or the next part is later than
    /// the receive timeout.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, TransportFailure> {
        match &mut self.unread {
            Unread::Live(response) => next_chunk(response, self.wait).await,
            #[cfg(feature = "test-support")]
            Unread::Whole(body) => Ok(body.take().filter(|bytes| !bytes.is_empty())),
        }
    }
}

/// How a request failed before a response was complete.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransportFailure {
    /// The server could not be reached.
    Offline,
    /// The connection broke or timed out after it opened.
    Transient,
    /// The verifier refused the certificate.
    Tls,
    /// The server answered with a body over the limit of the request; it was not read to the end.
    TooLarge,
}

impl From<TransportFailure> for HttpError {
    fn from(failure: TransportFailure) -> Self {
        match failure {
            TransportFailure::Offline => Self::Offline,
            TransportFailure::Transient => Self::Transient,
            TransportFailure::Tls => Self::Tls,
            TransportFailure::TooLarge => Self::TooLarge,
        }
    }
}

/// What a transport answers with.
pub type Reply = Result<WireResponse, TransportFailure>;
/// The future a transport function returns.
pub type ReplyFuture = Pin<Box<dyn Future<Output = Reply> + Send>>;

#[cfg(feature = "test-support")]
type Script = Box<dyn Fn(SentRequest) -> ReplyFuture + Send + Sync>;

#[cfg(feature = "test-support")]
pub struct Scripted {
    script: Script,
    record: Mutex<Vec<SentRequest>>,
}

#[cfg(feature = "test-support")]
impl std::fmt::Debug for Scripted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Scripted")
    }
}

#[cfg(feature = "test-support")]
impl Scripted {
    pub fn new(script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            script: Box::new(script),
            record: Mutex::new(Vec::new()),
        })
    }

    pub fn recorded(&self) -> Vec<SentRequest> {
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    async fn send(&self, request: SentRequest) -> Reply {
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        (self.script)(request).await
    }
}

#[derive(Debug)]
pub enum Transport {
    Network(reqwest::Client),
    #[cfg(feature = "test-support")]
    Scripted(Arc<Scripted>),
}

impl Transport {
    /// A reqwest client: platform verifier, no redirects (the client follows them itself),
    /// no decompression, and the timeouts of `SYNC-O6`.
    pub fn network() -> Result<Self, BuildError> {
        Self::built(builder())
    }

    /// [`Transport::network`] whose verifier also trusts `roots` (PEM), beside the platform's.
    /// It is the only place a root certificate enters, and only the `test-roots` feature
    /// compiles it.
    #[cfg(feature = "test-roots")]
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place a root certificate enters, compiled for TLS tests only (#562)"
    )]
    pub(crate) fn trusting(roots: &[&str]) -> Result<Self, BuildError> {
        let roots = roots
            .iter()
            .map(|pem| root_of(pem))
            .collect::<Result<Vec<_>, _>>()?;
        Self::built(builder().tls_certs_merge(roots))
    }

    fn built(builder: reqwest::ClientBuilder) -> Result<Self, BuildError> {
        builder.build().map(Self::Network).map_err(|_| BuildError)
    }

    pub async fn send(&self, request: SentRequest) -> Reply {
        self.send_within(request, Limits::default()).await
    }

    /// Sends the request and returns as soon as the status and the headers are in, leaving the
    /// body to [`Opened::chunk`]. No limit on its size applies; the timeouts do.
    ///
    /// # Errors
    /// The [`TransportFailure`] of the call.
    pub async fn open(
        &self,
        request: SentRequest,
        timeouts: Option<Timeouts>,
    ) -> Result<Opened, TransportFailure> {
        let limits = Limits {
            max_body: None,
            timeouts,
        };
        match self {
            Self::Network(client) => open_over(client, request, &Waits::of(limits)).await,
            #[cfg(feature = "test-support")]
            Self::Scripted(scripted) => scripted_open(scripted, request, limits).await,
        }
    }

    /// [`Transport::send`] under the limits of one request. A response that declares more
    /// bytes than `max_body`, or reaches more, is dropped as [`TransportFailure::TooLarge`];
    /// one that is slower than the timeouts is [`TransportFailure::Transient`].
    pub async fn send_within(&self, request: SentRequest, limits: Limits) -> Reply {
        match self {
            Self::Network(client) => send_over(client, request, &Waits::of(limits)).await,
            #[cfg(feature = "test-support")]
            Self::Scripted(scripted) => scripted_reply(scripted, request, limits).await,
        }
    }
}

/// The limits one request asks for; the default is no limit on the body and the timeouts of
/// `SYNC-O6`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Limits {
    /// The most bytes of response body to read, if limited.
    pub max_body: Option<u64>,
    /// The timeouts of the request, when it has its own.
    pub timeouts: Option<Timeouts>,
}

/// How long one request over the network waits, and the most body bytes it reads.
struct Waits {
    /// Until the response starts: the connection, the request and the status line.
    start: Duration,
    /// For each next part of the response body.
    read: Duration,
    size: u64,
}

impl Waits {
    fn of(limits: Limits) -> Self {
        Self {
            start: limits.timeouts.map_or(RECEIVE_TIMEOUT, start_limit),
            read: limits
                .timeouts
                .map_or(RECEIVE_TIMEOUT, |timeouts| timeouts.receive),
            size: limits.max_body.unwrap_or(u64::MAX),
        }
    }
}

/// reqwest does not say when the body of a request has gone out, so the time to send it and the
/// wait for the answer share one limit: their sum.
const fn start_limit(timeouts: Timeouts) -> Duration {
    timeouts.send.saturating_add(timeouts.receive)
}

/// A wait that ran out is a connection that timed out.
async fn timed<T>(limit: Duration, wait: impl Future<Output = T>) -> Result<T, TransportFailure> {
    tokio::time::timeout(limit, wait)
        .await
        .map_err(|_| TransportFailure::Transient)
}

/// The scripted answer, under the same size limit as a real one. A request with its own
/// timeouts gives up when the answer does not start in time, as over the network; any other
/// request waits as long as its caller does.
#[cfg(feature = "test-support")]
async fn scripted_reply(scripted: &Scripted, request: SentRequest, limits: Limits) -> Reply {
    let wire = match limits.timeouts {
        Some(timeouts) => timed(start_limit(timeouts), scripted.send(request)).await?,
        None => scripted.send(request).await,
    };
    within(wire?, limits.max_body.unwrap_or(u64::MAX))
}

#[cfg(feature = "test-support")]
async fn scripted_open(
    scripted: &Scripted,
    request: SentRequest,
    limits: Limits,
) -> Result<Opened, TransportFailure> {
    let wire = scripted_reply(scripted, request, limits).await?;
    Ok(Opened::whole(wire, Waits::of(limits).read))
}

/// Installs `ring` as the process-wide crypto provider, once. reqwest is built with
/// `rustls-no-provider` (#666) and panics when it builds a client and finds none. An `Err` from
/// `install_default` means a provider is already installed, which serves the same purpose, so it
/// is left alone. Trust is not touched: the verifier stays the platform one.
fn install_provider() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        drop(rustls::crypto::ring::default_provider().install_default());
    });
}

/// What every network client is built from; trust is left to the platform verifier. The receive
/// timeout is not set here: [`send_over`] applies it, so a request can bring its own.
fn builder() -> reqwest::ClientBuilder {
    install_provider();
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
}

/// One root from PEM. reqwest reads PEM that holds no certificate as no root at all, so a text
/// that is not exactly one certificate is refused here.
#[cfg(feature = "test-roots")]
fn root_of(pem: &str) -> Result<reqwest::Certificate, BuildError> {
    let mut found =
        reqwest::Certificate::from_pem_bundle(pem.as_bytes()).map_err(|_| BuildError)?;
    match (found.pop(), found.is_empty()) {
        (Some(root), true) => Ok(root),
        _ => Err(BuildError),
    }
}

async fn send_over(client: &reqwest::Client, request: SentRequest, waits: &Waits) -> Reply {
    let head = head_over(client, request, waits).await?;
    if declares_over(&head.headers, waits.size) {
        return Err(TransportFailure::TooLarge);
    }
    let body = read_body(head.response, waits).await?;
    Ok(WireResponse {
        status: head.status,
        headers: head.headers,
        body,
    })
}

/// The status and headers of an answer, and the body still to read.
struct Head {
    status: StatusCode,
    headers: HeaderMap,
    response: reqwest::Response,
}

/// The request sent and the head of the answer read.
async fn head_over(
    client: &reqwest::Client,
    request: SentRequest,
    waits: &Waits,
) -> Result<Head, TransportFailure> {
    let mut builder = client
        .request(request.method, request.url)
        .headers(request.headers);
    if let Some(body) = request.body {
        builder = builder.body(body);
    }
    let sent = timed(waits.start, builder.send()).await?;
    let response = sent.map_err(|error| failure_of(&error))?;
    Ok(Head {
        status: response.status(),
        headers: response.headers().clone(),
        response,
    })
}

async fn open_over(
    client: &reqwest::Client,
    request: SentRequest,
    waits: &Waits,
) -> Result<Opened, TransportFailure> {
    let head = head_over(client, request, waits).await?;
    Ok(Opened {
        status: head.status,
        headers: head.headers,
        unread: Unread::Live(head.response),
        wait: waits.read,
    })
}

/// The body, chunk by chunk, given up as soon as it passes the size limit or a chunk is late.
async fn read_body(
    mut response: reqwest::Response,
    waits: &Waits,
) -> Result<Bytes, TransportFailure> {
    let mut body = BytesMut::new();
    while let Some(chunk) = next_chunk(&mut response, waits.read).await? {
        append(&mut body, &chunk, waits.size)?;
    }
    Ok(body.freeze())
}

async fn next_chunk(
    response: &mut reqwest::Response,
    limit: Duration,
) -> Result<Option<Bytes>, TransportFailure> {
    timed(limit, response.chunk())
        .await?
        .map_err(|error| failure_of(&error))
}

fn append(body: &mut BytesMut, chunk: &[u8], limit: u64) -> Result<(), TransportFailure> {
    body.extend_from_slice(chunk);
    (!is_over(body.len(), limit))
        .then_some(())
        .ok_or(TransportFailure::TooLarge)
}

fn is_over(length: usize, limit: u64) -> bool {
    u64::try_from(length).map_or(true, |length| length > limit)
}

/// Whether `Content-Length` announces more than `limit`.
fn declares_over(headers: &HeaderMap, limit: u64) -> bool {
    headers
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok()?.parse::<u64>().ok())
        .is_some_and(|declared| declared > limit)
}

/// A scripted response under the same limit as a real one.
#[cfg(feature = "test-support")]
fn within(wire: WireResponse, limit: u64) -> Reply {
    let over = declares_over(&wire.headers, limit) || is_over(wire.body.len(), limit);
    (!over).then_some(wire).ok_or(TransportFailure::TooLarge)
}

fn failure_of(error: &reqwest::Error) -> TransportFailure {
    match (refuses_certificate(error), error.is_connect()) {
        (true, _) => TransportFailure::Tls,
        (false, true) => TransportFailure::Offline,
        (false, false) => TransportFailure::Transient,
    }
}

/// Whether a failure or one of its causes is a certificate the verifier refused.
///
/// That is the rustls error `InvalidCertificate`, whatever its reason: unknown issuer, another
/// name, expired, not valid yet, revoked, bad signature, bad encoding, or a reason of the
/// platform verifier. The text of a cause decides nothing. Any other TLS failure, also one that
/// names a certificate (an alert of the server, no certificate presented, a verifier that could
/// not run), is not a refusal.
pub fn refuses_certificate(error: &(dyn Error + 'static)) -> bool {
    std::iter::successors(Some(error), |&cause| cause_of(cause)).any(|cause| {
        matches!(
            cause.downcast_ref::<rustls::Error>(),
            Some(rustls::Error::InvalidCertificate(_))
        )
    })
}

/// The next cause in the chain.
///
/// An `io::Error` that wraps another error reports that error's source as its own and so skips
/// the error itself; tokio-rustls hands the rustls error over wrapped that way, so the wrapped
/// error is taken from the `io::Error` directly.
fn cause_of<'chain>(error: &'chain (dyn Error + 'static)) -> Option<&'chain (dyn Error + 'static)> {
    error
        .downcast_ref::<std::io::Error>()
        .and_then(std::io::Error::get_ref)
        .map(plain)
        .or_else(|| error.source())
}

/// The same error without the marker traits, as `Error::source` gives a cause.
fn plain<'chain>(
    error: &'chain (dyn Error + Send + Sync + 'static),
) -> &'chain (dyn Error + 'static) {
    error
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io::{Error as IoError, ErrorKind};
    use std::sync::Arc;
    use std::time::Duration;

    use rustls::pki_types::{DnsName, ServerName, UnixTime};
    use rustls::{
        AlertDescription, CertRevocationListError, CertificateError, Error as TlsError,
        InvalidMessage, OtherError, PeerIncompatible,
    };

    use super::refuses_certificate;

    /// What reqwest and hyper-util put above a cause: an error that names it as its source.
    #[derive(Debug, thiserror::Error)]
    #[error("error sending request")]
    struct Sending(#[source] Box<dyn Error + Send + Sync>);

    /// An error that only reads like a refusal: the words of rustls, and no rustls error.
    #[derive(Debug, thiserror::Error)]
    #[error("invalid peer certificate: UnknownIssuer")]
    struct Worded;

    /// The chain of a failed handshake as reqwest reports it: the request error, the connect
    /// error of hyper-util, then the `io::Error` in which tokio-rustls hands over the cause.
    fn handshake(cause: TlsError) -> Sending {
        let wrapped = IoError::new(ErrorKind::InvalidData, cause);
        Sending(Box::new(Sending(Box::new(wrapped))))
    }

    fn second(seconds: u64) -> UnixTime {
        UnixTime::since_unix_epoch(Duration::from_secs(seconds))
    }

    /// Reasons the webpki verifier of the host gives. rustls 0.23.47 reports a wrong name as
    /// `NotValidForNameContext` and the dates as `ExpiredContext` and `NotValidYetContext`; the
    /// forms without context are what older versions and other verifiers give.
    ///
    /// This list and the next are examples, not a contract: the classifier matches
    /// `InvalidCertificate(_)` and looks at no reason.
    fn reasons_of_the_host() -> Vec<CertificateError> {
        vec![
            CertificateError::UnknownIssuer,
            CertificateError::NotValidForName,
            CertificateError::NotValidForNameContext {
                expected: ServerName::DnsName(DnsName::try_from("localhost").expect("a name")),
                presented: vec!["elsewhere.test".to_owned()],
            },
            CertificateError::Expired,
            CertificateError::ExpiredContext {
                time: second(2),
                not_after: second(1),
            },
            CertificateError::NotValidYet,
            CertificateError::NotValidYetContext {
                time: second(1),
                not_before: second(2),
            },
            CertificateError::BadSignature,
            CertificateError::UnhandledCriticalExtension,
            CertificateError::InvalidPurpose,
            CertificateError::UnknownRevocationStatus,
            CertificateError::ExpiredRevocationList,
            CertificateError::InvalidOcspResponse,
            CertificateError::ApplicationVerificationFailure,
        ]
    }

    /// Reasons the Android verifier of rustls-platform-verifier 0.7.1 gives: for the statuses
    /// of the platform, `Expired`, `UnknownIssuer`, `Revoked`, `BadEncoding`, and `Other`
    /// around its own error for a bad extension; for the name check it leaves to rustls, what
    /// rustls gives (`NotValidForNameContext` in 0.23.47).
    fn reasons_of_android() -> Vec<CertificateError> {
        vec![
            CertificateError::Expired,
            CertificateError::UnknownIssuer,
            CertificateError::Revoked,
            CertificateError::BadEncoding,
            CertificateError::Other(OtherError(Arc::new(Worded))),
        ]
    }

    /// TLS failures that are not a refused certificate, though their text holds the word.
    fn failures_that_name_a_certificate() -> Vec<TlsError> {
        vec![
            TlsError::General("No CA certificates were loaded from the system".to_owned()),
            TlsError::NoCertificatesPresented,
            TlsError::InvalidCertRevocationList(CertRevocationListError::BadSignature),
            TlsError::AlertReceived(AlertDescription::BadCertificate),
            TlsError::AlertReceived(AlertDescription::CertificateRequired),
            TlsError::AlertReceived(AlertDescription::CertificateExpired),
        ]
    }

    /// TLS failures that have nothing to do with a certificate. The two `General` ones are what
    /// the Android verifier answers when it cannot run at all.
    fn other_failures() -> Vec<TlsError> {
        vec![
            TlsError::AlertReceived(AlertDescription::ProtocolVersion),
            TlsError::AlertReceived(AlertDescription::HandshakeFailure),
            TlsError::PeerIncompatible(PeerIncompatible::Tls12NotOffered),
            TlsError::InvalidMessage(InvalidMessage::InvalidContentType),
            TlsError::General("No system trust stores available".to_owned()),
            TlsError::General("failed to call native verifier: Error".to_owned()),
            TlsError::FailedToGetCurrentTime,
        ]
    }

    fn is_refusal(cause: &TlsError) -> bool {
        refuses_certificate(&handshake(cause.clone()))
    }

    fn names_a_certificate(cause: &TlsError) -> bool {
        cause
            .to_string()
            .to_ascii_lowercase()
            .contains("certificate")
    }

    /// Those of `causes` that are taken for a refused certificate.
    fn refusals_among(causes: Vec<TlsError>) -> Vec<TlsError> {
        causes.into_iter().filter(is_refusal).collect()
    }

    #[test]
    fn every_reason_of_a_refused_certificate_is_recognised() {
        let reasons = reasons_of_the_host()
            .into_iter()
            .chain(reasons_of_android())
            .map(TlsError::InvalidCertificate);
        let missed: Vec<_> = reasons.filter(|cause| !is_refusal(cause)).collect();
        assert_eq!(missed, Vec::new());
    }

    #[test]
    fn a_tls_failure_that_only_names_a_certificate_is_not_a_refusal() {
        let causes = failures_that_name_a_certificate();
        assert!(causes.iter().all(names_a_certificate), "{causes:?}");
        assert_eq!(refusals_among(causes), Vec::new());
    }

    #[test]
    fn another_tls_failure_is_not_a_refusal() {
        assert_eq!(refusals_among(other_failures()), Vec::new());
    }

    /// The text match this replaced took any cause with the word for a refusal.
    #[test]
    fn the_words_of_a_refusal_without_the_typed_error_are_not_a_refusal() {
        let worded = IoError::other(Worded);
        assert!(!refuses_certificate(&Sending(Box::new(Worded))));
        assert!(!refuses_certificate(&Sending(Box::new(worded))));
    }

    #[test]
    fn the_typed_error_is_found_wherever_it_sits_in_the_chain() {
        let refusal = || TlsError::InvalidCertificate(CertificateError::UnknownIssuer);
        let twice = IoError::other(IoError::other(refusal()));
        assert!(refuses_certificate(&refusal()));
        assert!(refuses_certificate(&Sending(Box::new(refusal()))));
        assert!(refuses_certificate(&IoError::other(refusal())));
        assert!(refuses_certificate(&Sending(Box::new(twice))));
    }

    #[test]
    fn a_failure_with_no_tls_cause_is_not_a_refusal() {
        let closed = IoError::from(ErrorKind::ConnectionRefused);
        let reset = IoError::other(IoError::from(ErrorKind::ConnectionReset));
        assert!(!refuses_certificate(&Sending(Box::new(closed))));
        assert!(!refuses_certificate(&Sending(Box::new(reset))));
    }
}
