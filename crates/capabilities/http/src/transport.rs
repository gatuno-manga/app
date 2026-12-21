//! The one function every request goes through: over reqwest, or over a scripted function in
//! tests (`test-support`). The origin rule, the generation rule and the error mapping run in
//! the client, before and after it.

use std::error::Error;
use std::future::Future;
use std::pin::Pin;
#[cfg(feature = "test-support")]
use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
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
}

impl From<TransportFailure> for HttpError {
    fn from(failure: TransportFailure) -> Self {
        match failure {
            TransportFailure::Offline => Self::Offline,
            TransportFailure::Transient => Self::Transient,
            TransportFailure::Tls => Self::Tls,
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
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(RECEIVE_TIMEOUT)
            .build()
            .map(Self::Network)
            .map_err(|_| BuildError)
    }

    pub async fn send(&self, request: SentRequest) -> Reply {
        match self {
            Self::Network(client) => send_over(client, request).await,
            #[cfg(feature = "test-support")]
            Self::Scripted(scripted) => scripted.send(request).await,
        }
    }
}

async fn send_over(client: &reqwest::Client, request: SentRequest) -> Reply {
    let mut builder = client
        .request(request.method, request.url)
        .headers(request.headers);
    if let Some(body) = request.body {
        builder = builder.body(body);
    }
    let response = builder.send().await.map_err(|error| failure_of(&error))?;
    let (status, headers) = (response.status(), response.headers().clone());
    let body = response.bytes().await.map_err(|error| failure_of(&error))?;
    Ok(WireResponse {
        status,
        headers,
        body,
    })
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
