use std::convert::Infallible;
use std::future::{Future, ready};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex as AsyncMutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::{AbortHandle, JoinSet, yield_now};
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;
#[expect(
    clippy::disallowed_types,
    reason = "a test listener checks client certificates against the test CA"
)]
use tokio_rustls::rustls::RootCertStore;
use tokio_rustls::rustls::crypto::aws_lc_rs::default_provider;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::server::WebPkiClientVerifier;
use tokio_rustls::rustls::version::TLS13;
use tokio_rustls::rustls::{AlertDescription, Error as TlsError, ServerConfig};

use crate::tls::IssuedCertificate;
use crate::{TestCa, TestkitError, Validity};

/// A request the listener got, after the TLS handshake.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedRequest {
    /// The method, such as `GET`.
    pub method: String,
    /// The path, without the query.
    pub path: String,
}

/// What the script answers a request with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptedResponse {
    status: u16,
    body: Vec<u8>,
}

impl ScriptedResponse {
    /// A response with a status and a body. A status outside 100 to 999 is sent as 500.
    #[must_use]
    pub fn new(status: u16, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            body: body.into(),
        }
    }
}

/// Why a TLS handshake with the listener did not complete, as the listener saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The client got the certificate and sent the `unknown_ca` alert: it knows no root with
    /// the name of the issuer. (A root of the same name and another key is not this: the
    /// signature check fails, with another alert. Every [`TestCa`] has its own name.)
    UnknownIssuer,
    /// The client got the certificate and sent the `bad_certificate` alert, which rustls sends
    /// for a certificate that is not valid for the name the client connected under.
    BadCertificate,
    /// The client got the certificate and sent the `certificate_expired` alert, which rustls
    /// sends for a certificate whose validity period has ended or has not started.
    OutsideValidity,
    /// The listener asked for a client certificate and the client sent none. Only a listener of
    /// [`HttpsListener::start_demanding_client_certificate`] reports it.
    NoClientCertificate,
    /// Another alert, or the connection broke before the handshake ended.
    Other,
}

impl Refusal {
    fn of(error: &std::io::Error) -> Self {
        let cause = error
            .get_ref()
            .and_then(|inner| inner.downcast_ref::<TlsError>());
        match cause {
            Some(TlsError::AlertReceived(alert)) => Self::of_alert(*alert),
            Some(TlsError::NoCertificatesPresented) => Self::NoClientCertificate,
            _ => Self::Other,
        }
    }

    /// What the alert of the client says of the certificate.
    const fn of_alert(alert: AlertDescription) -> Self {
        match alert {
            AlertDescription::UnknownCA => Self::UnknownIssuer,
            AlertDescription::BadCertificate => Self::BadCertificate,
            AlertDescription::CertificateExpired => Self::OutsideValidity,
            _ => Self::Other,
        }
    }
}

/// How long [`HttpsListener::refusal`] waits. It guards a broken test against a hang; a test
/// that passes never waits this long.
const REFUSAL_GUARD: Duration = Duration::from_secs(10);

type Script = Box<dyn Fn(&ReceivedRequest) -> ScriptedResponse + Send + Sync>;

struct Shared {
    script: Script,
    received: Mutex<Vec<ReceivedRequest>>,
    refused: UnboundedSender<Refusal>,
}

impl Shared {
    /// Records a handshake that did not complete. The receiver lives as long as the fixture; a
    /// send after it is gone has no reader and is dropped.
    fn refuse(&self, error: &std::io::Error) {
        self.refused.send(Refusal::of(error)).ok();
    }
}

/// An HTTPS server (HTTP/1.1 over TLS) on a random loopback port.
///
/// Its certificate is signed by the [`TestCa`] of the test for the host name the test chooses,
/// and it holds no other name: a client that connects under another name must refuse it. Each
/// request that passes the handshake is recorded and answered by the script, and each handshake
/// that does not complete is recorded with its reason. The server stops when the fixture is
/// dropped.
#[derive(Debug)]
pub struct HttpsListener {
    addr: SocketAddr,
    host: String,
    ca_pem: String,
    shared: Arc<Shared>,
    refusals: AsyncMutex<UnboundedReceiver<Refusal>>,
    accepting: AbortHandle,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Shared")
    }
}

impl HttpsListener {
    /// Starts the server with a certificate `authority` issues for `host`.
    ///
    /// It runs on the current tokio runtime, so call it inside [`crate::block_on`].
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError`] when the certificate cannot be issued, the TLS configuration is
    /// refused or the port cannot be bound.
    pub async fn start(
        authority: &TestCa,
        host: &str,
        script: impl Fn(&ReceivedRequest) -> ScriptedResponse + Send + Sync + 'static,
    ) -> Result<Self, TestkitError> {
        Self::start_dated(authority, (host, Validity::Current), script).await
    }

    /// [`HttpsListener::start`] with the validity period of the certificate chosen: a server
    /// whose certificate has expired or is not valid yet.
    ///
    /// # Errors
    ///
    /// The same as [`HttpsListener::start`].
    pub async fn start_dated(
        authority: &TestCa,
        (host, validity): (&str, Validity),
        script: impl Fn(&ReceivedRequest) -> ScriptedResponse + Send + Sync + 'static,
    ) -> Result<Self, TestkitError> {
        let acceptor = acceptor(&authority.issue_dated(host, validity)?)?;
        Self::serving(authority, (host, acceptor), script).await
    }

    /// [`HttpsListener::start`] for a server that speaks TLS 1.3 only and demands a client
    /// certificate of `authority`.
    ///
    /// In TLS 1.3 the handshake of a client that has none completes on its side: the server
    /// refuses afterwards, with the `certificate_required` alert, and the client learns of it
    /// when it reads the answer to its request. [`HttpsListener::refusal`] then gives
    /// [`Refusal::NoClientCertificate`].
    ///
    /// # Errors
    ///
    /// The same as [`HttpsListener::start`].
    pub async fn start_demanding_client_certificate(
        authority: &TestCa,
        host: &str,
        script: impl Fn(&ReceivedRequest) -> ScriptedResponse + Send + Sync + 'static,
    ) -> Result<Self, TestkitError> {
        let acceptor = demanding_acceptor(authority, &authority.issue(host)?)?;
        Self::serving(authority, (host, acceptor), script).await
    }

    async fn serving(
        authority: &TestCa,
        (host, acceptor): (&str, TlsAcceptor),
        script: impl Fn(&ReceivedRequest) -> ScriptedResponse + Send + Sync + 'static,
    ) -> Result<Self, TestkitError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let addr = listener.local_addr()?;
        let (refused, refusals) = unbounded_channel();
        let shared = Arc::new(Shared {
            script: Box::new(script),
            received: Mutex::new(Vec::new()),
            refused,
        });
        let accepting = tokio::spawn(accept(listener, acceptor, Arc::clone(&shared)));
        Ok(Self {
            addr,
            host: host.to_owned(),
            ca_pem: authority.ca_pem().to_owned(),
            shared,
            refusals: AsyncMutex::new(refusals),
            accepting: accepting.abort_handle(),
        })
    }

    /// The loopback address the server listens on.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Base URI under the host name of the certificate, such as `https://localhost:41234`,
    /// without a trailing slash. A client reaches the server through it only when the name
    /// resolves to loopback.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("https://{}:{}", self.host, self.addr.port())
    }

    /// The CA certificate that signed the server's, as PEM.
    #[must_use]
    pub fn ca_pem(&self) -> &str {
        &self.ca_pem
    }

    /// The requests that passed the handshake, in order.
    #[must_use]
    pub fn received(&self) -> Vec<ReceivedRequest> {
        self.shared
            .received
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The next handshake that did not complete, in the order they ended, and why. It waits
    /// for one, so call it after the client reported its failure: the listener may learn of
    /// the refusal a moment later than the client. `None` when none came.
    pub async fn refusal(&self) -> Option<Refusal> {
        let mut refusals = self.refusals.lock().await;
        timeout(REFUSAL_GUARD, refusals.recv()).await.ok().flatten()
    }
}

impl Drop for HttpsListener {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

/// The TLS side of the server: one certificate, no client authentication. The crypto provider
/// is named, so the fixture does not depend on a process default.
fn acceptor(issued: &IssuedCertificate) -> Result<TlsAcceptor, TestkitError> {
    let cert = CertificateDer::from(issued.cert_der().to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(issued.key_der().to_vec()));
    let config = ServerConfig::builder_with_provider(Arc::new(default_provider()))
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// The same server side for TLS 1.3 only, with a client certificate of `authority` demanded.
#[expect(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "a test listener checks client certificates against the test CA"
)]
fn demanding_acceptor(
    authority: &TestCa,
    issued: &IssuedCertificate,
) -> Result<TlsAcceptor, TestkitError> {
    let provider = Arc::new(default_provider());
    let mut roots = RootCertStore::empty();
    roots.add(CertificateDer::from(authority.ca_der().to_vec()))?;
    let verifier =
        WebPkiClientVerifier::builder_with_provider(Arc::new(roots), Arc::clone(&provider))
            .build()?;
    let cert = CertificateDer::from(issued.cert_der().to_vec());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(issued.key_der().to_vec()));
    let config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&TLS13])?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![cert], key)?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// Accepts until the task is aborted. The connections live in the set, so they end with it;
/// the ended ones are taken out at each turn. A failed accept does not end the loop.
async fn accept(listener: TcpListener, acceptor: TlsAcceptor, shared: Arc<Shared>) {
    let mut connections = JoinSet::new();
    loop {
        let stream = accepted(&listener).await;
        reap(&mut connections);
        let task = stream.map(|stream| serve(acceptor.clone(), stream, Arc::clone(&shared)));
        admit(&mut connections, task);
    }
}

/// The next connection, or `None` for a failed accept (a connection reset before it was taken,
/// no descriptor left): the other tasks run before the caller tries again.
async fn accepted(listener: &TcpListener) -> Option<TcpStream> {
    let stream = listener.accept().await.ok().map(|(stream, _)| stream);
    if stream.is_none() {
        yield_now().await;
    }
    stream
}

fn reap(connections: &mut JoinSet<()>) {
    while connections.try_join_next().is_some() {}
}

fn admit(connections: &mut JoinSet<()>, task: Option<impl Future<Output = ()> + Send + 'static>) {
    if let Some(task) = task {
        connections.spawn(task);
    }
}

/// One connection. A handshake that does not complete (the client refused the certificate) is
/// recorded and ends here.
async fn serve(acceptor: TlsAcceptor, stream: TcpStream, shared: Arc<Shared>) {
    let tls = match acceptor.accept(stream).await {
        Ok(tls) => tls,
        Err(error) => return shared.refuse(&error),
    };
    let service = service_fn(move |request| ready(Ok::<_, Infallible>(answer(&shared, &request))));
    drop(
        http1::Builder::new()
            .serve_connection(TokioIo::new(tls), service)
            .await,
    );
}

/// Records the request and answers it as the script says.
fn answer(shared: &Shared, request: &Request<Incoming>) -> Response<Full<Bytes>> {
    let received = ReceivedRequest {
        method: request.method().as_str().to_owned(),
        path: request.uri().path().to_owned(),
    };
    let scripted = (shared.script)(&received);
    shared
        .received
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(received);
    let mut response = Response::new(Full::new(Bytes::from(scripted.body)));
    *response.status_mut() =
        StatusCode::from_u16(scripted.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    response
}
