use std::convert::Infallible;
use std::future::ready;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use http_body_util::Full;
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{AbortHandle, JoinSet};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs::default_provider;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

use crate::tls::IssuedCertificate;
use crate::{TestCa, TestkitError};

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

type Script = Box<dyn Fn(&ReceivedRequest) -> ScriptedResponse + Send + Sync>;

struct Shared {
    script: Script,
    received: Mutex<Vec<ReceivedRequest>>,
}

/// An HTTPS server (HTTP/1.1 over TLS) on a random loopback port.
///
/// Its certificate is signed by the [`TestCa`] of the test for the host name the test chooses,
/// and it holds no other name: a client that connects under another name must refuse it. Each
/// request that passes the handshake is recorded and answered by the script. The server stops
/// when the fixture is dropped.
#[derive(Debug)]
pub struct HttpsListener {
    addr: SocketAddr,
    host: String,
    ca_pem: String,
    shared: Arc<Shared>,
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
        let acceptor = acceptor(&authority.issue(host)?)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let addr = listener.local_addr()?;
        let shared = Arc::new(Shared {
            script: Box::new(script),
            received: Mutex::new(Vec::new()),
        });
        let accepting = tokio::spawn(accept(listener, acceptor, Arc::clone(&shared)));
        Ok(Self {
            addr,
            host: host.to_owned(),
            ca_pem: authority.ca_pem().to_owned(),
            shared,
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

/// Accepts until the task is aborted. The connections live in the set, so they end with it.
async fn accept(listener: TcpListener, acceptor: TlsAcceptor, shared: Arc<Shared>) {
    let mut connections = JoinSet::new();
    while let Ok((stream, _)) = listener.accept().await {
        connections.spawn(serve(acceptor.clone(), stream, Arc::clone(&shared)));
    }
}

/// One connection. A handshake the client gives up on (it refused the certificate) ends here.
async fn serve(acceptor: TlsAcceptor, stream: TcpStream, shared: Arc<Shared>) {
    let Ok(tls) = acceptor.accept(stream).await else {
        return;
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
