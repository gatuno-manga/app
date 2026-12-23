//! The one function every request goes through: over reqwest, or over a scripted function in
//! tests (`test-support`). The origin rule, the generation rule and the error mapping run in
//! the client, before and after it.

use std::error::Error;
use std::future::Future;
use std::pin::Pin;
#[cfg(feature = "test-support")]
use std::sync::{Arc, Mutex, PoisonError};

use bytes::{Bytes, BytesMut};
use http::header::CONTENT_LENGTH;
use http::{HeaderMap, Method, StatusCode};
use url::Url;

use crate::constants::{CONNECT_TIMEOUT, RECEIVE_TIMEOUT};
use crate::error::{BuildError, HttpError};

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
        self.send_capped(request, None).await
    }

    /// [`Transport::send`] with a limit on the body, in bytes. A response that declares more, or
    /// reaches more, is dropped as [`TransportFailure::TooLarge`].
    pub async fn send_capped(&self, request: SentRequest, limit: Option<u64>) -> Reply {
        let limit = limit.unwrap_or(u64::MAX);
        match self {
            Self::Network(client) => send_over(client, request, limit).await,
            #[cfg(feature = "test-support")]
            Self::Scripted(scripted) => within(scripted.send(request).await?, limit),
        }
    }
}

/// What every network client is built from; trust is left to the platform verifier.
fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(RECEIVE_TIMEOUT)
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

async fn send_over(client: &reqwest::Client, request: SentRequest, limit: u64) -> Reply {
    let mut builder = client
        .request(request.method, request.url)
        .headers(request.headers);
    if let Some(body) = request.body {
        builder = builder.body(body);
    }
    let response = builder.send().await.map_err(|error| failure_of(&error))?;
    let (status, headers) = (response.status(), response.headers().clone());
    if declares_over(&headers, limit) {
        return Err(TransportFailure::TooLarge);
    }
    let body = read_body(response, limit).await?;
    Ok(WireResponse {
        status,
        headers,
        body,
    })
}

/// The body, chunk by chunk, given up as soon as it passes `limit`.
async fn read_body(mut response: reqwest::Response, limit: u64) -> Result<Bytes, TransportFailure> {
    let mut body = BytesMut::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| failure_of(&error))? {
        append(&mut body, &chunk, limit)?;
    }
    Ok(body.freeze())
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
    match (mentions_certificate(error), error.is_connect()) {
        (true, _) => TransportFailure::Tls,
        (false, true) => TransportFailure::Offline,
        (false, false) => TransportFailure::Transient,
    }
}

/// Whether a failure or one of its causes is a certificate the verifier refused. rustls words
/// every such refusal as "invalid peer certificate: <reason>".
pub fn mentions_certificate(error: &(dyn Error + 'static)) -> bool {
    std::iter::successors(Some(error), |&cause| cause.source()).any(|cause| {
        cause
            .to_string()
            .to_ascii_lowercase()
            .contains("certificate")
    })
}

#[cfg(test)]
mod tests {
    use super::mentions_certificate;

    #[derive(Debug, thiserror::Error)]
    #[error("invalid peer certificate: UnknownIssuer")]
    struct Refused;

    #[derive(Debug, thiserror::Error)]
    #[error("tcp connect error: connection refused")]
    struct Closed;

    #[derive(Debug, thiserror::Error)]
    #[error("error sending request")]
    struct SendingRefused(#[source] Refused);

    #[derive(Debug, thiserror::Error)]
    #[error("error sending request")]
    struct SendingClosed(#[source] Closed);

    #[test]
    fn a_certificate_refusal_in_the_chain_is_recognised() {
        assert!(mentions_certificate(&SendingRefused(Refused)));
    }

    #[test]
    fn a_refused_connection_is_not_a_certificate_refusal() {
        assert!(!mentions_certificate(&SendingClosed(Closed)));
    }
}
