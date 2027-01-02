use std::net::SocketAddr;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::join;
use tokio::net::TcpStream;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::task::unconstrained;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

use crate::routes::api_allows;

/// The liveness endpoint `gatuno-http` probes at start (`endpoint::HEALTH_LIVENESS`; the testkit
/// sits below that crate, and a test of the client pins the two together).
const HEALTH_LIVENESS: &str = "/health/liveness";

/// The lowest priority of wiremock (a higher number loses), so a test that mounts its own health
/// stub is answered by that one.
const DEFAULT_PRIORITY: u8 = u8::MAX;

/// The priority of the stubs that win over those of a test.
const FIRST_PRIORITY: u8 = 1;

/// The path of the request [`HttpMock::reset`] sends to its own server.
const GATE: &str = "/gatuno-testkit/reset";

/// How often [`HttpMock::stop`] tries to take the port, and how long it waits in between.
const STOP_TRIES: u32 = 500;
const STOP_PAUSE: Duration = Duration::from_millis(10);

/// A plain-HTTP mock server on a random loopback port.
///
/// Mount stubs on [`HttpMock::server`]; unmatched requests get a 404, except `GET
/// /health/liveness`, which answers 200 at the lowest priority so a client built over the mock
/// stays reachable (#653). [`HttpMock::start_without_health`] leaves it out, and
/// [`HttpMock::reset`] is the way to replace the stubs without losing it.
///
/// A request for a path of the api with a method the api does not have for it
/// ([`crate::api_methods`]) gets the 404 of the api, whatever the test mounted, and the test fails
/// when the fixture is dropped: a stub that matches the path alone cannot hide it (#977). The
/// server stops when the fixture is dropped, and wiremock verifies the
/// expectations of every mounted stub at that point.
#[derive(Debug)]
pub struct HttpMock {
    server: MockServer,
    health: Health,
    /// After the server, so that nothing is recorded any more when it is checked.
    wrong_methods: WrongMethods,
}

/// Whether the server came with the health stub, which a reset then keeps.
#[derive(Debug, Clone, Copy)]
enum Health {
    Answered,
    Unanswered,
}

impl HttpMock {
    /// Starts the server with the health endpoint answering 200. A stub a test mounts for the
    /// same path wins over it.
    pub async fn start() -> Self {
        Self::start_without_health().await.with_health().await
    }

    /// [`HttpMock::start`] on the port of a [`crate::RefusedPort`], for a server that "comes
    /// back" at the address a client already holds. The port was never free in between.
    ///
    /// # Errors
    ///
    /// Returns [`crate::TestkitError::IoFailure`] when the port cannot listen.
    pub async fn start_on(port: crate::RefusedPort) -> Result<Self, crate::TestkitError> {
        drop(tokio_rustls::rustls::crypto::ring::default_provider().install_default());
        let server = MockServer::builder()
            .listener(port.into_listener()?)
            .start()
            .await;
        Ok(Self::over(server).await.with_health().await)
    }

    /// Stops the server and keeps its port refusing connections, for a server that "goes away"
    /// under a client. It ends the open connections too. [`HttpMock::start_on`] brings it back.
    ///
    /// # Errors
    ///
    /// Returns [`crate::TestkitError::IoFailure`] when the port is not free after a few seconds.
    pub async fn stop(self) -> Result<crate::RefusedPort, crate::TestkitError> {
        let address = *self.server.address();
        drop(self);
        released(address).await
    }

    /// The fixture over a new server, with the stub that refuses a wrong method.
    async fn over(server: MockServer) -> Self {
        let wrong_methods = WrongMethods::default();
        server.register(wrong_methods.stub()).await;
        Self {
            server,
            health: Health::Unanswered,
            wrong_methods,
        }
    }

    async fn with_health(self) -> Self {
        self.server.register(health_stub()).await;
        Self {
            health: Health::Answered,
            ..self
        }
    }

    /// Forgets every stub a test mounted and every request recorded so far, and keeps the health
    /// endpoint: the way to change what the server answers in the middle of a test.
    ///
    /// The reset of wiremock drops the health stub too. A liveness probe that comes after it gets
    /// a 404 and the client goes offline, so `clippy.toml` refuses it (#911).
    ///
    /// No request finds the server without its health stub. One that arrived before keeps its old
    /// answer and is not in the record; one that comes later finds only what is mounted after
    /// this. As with wiremock, the expectations of the dropped stubs are not verified.
    ///
    /// A server of [`HttpMock::start_without_health`] stays without it. For a server that stops
    /// being healthy, mount a stub for the endpoint: it wins over this one.
    ///
    /// # Errors
    ///
    /// Returns [`crate::TestkitError::IoFailure`] when the server does not take a connection.
    pub async fn reset(&self) -> Result<(), crate::TestkitError> {
        unconstrained(self.forget_all_but_own()).await
    }

    /// Calls of wiremock, and a request that waits for its lock would get in between them. So
    /// the server is kept busy until all wait for the lock, which goes by order of arrival.
    async fn forget_all_but_own(&self) -> Result<(), crate::TestkitError> {
        let busy = self.busy().await?;
        let methods = self.server.register(self.wrong_methods.stub());
        join!(biased; self.forget(), methods, mount_health(&self.server, self.health), release(busy));
        Ok(())
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the one reset, which puts the health stub back"
    )]
    async fn forget(&self) {
        self.server.reset().await;
    }

    /// Keeps the only thread of the server, and the lock of its stubs, in the answer to a request
    /// of our own until the result is dropped.
    async fn busy(&self) -> Result<Busy, crate::TestkitError> {
        let (entered, mut inside) = unbounded_channel();
        let (open, opened) = channel();
        let opened = Mutex::new(opened);
        let gate = Mock::given(path(GATE)).respond_with(Gate { entered, opened });
        self.server
            .register(gate.with_priority(FIRST_PRIORITY))
            .await;
        let mut asking = TcpStream::connect(self.server.address()).await?;
        let request = format!("GET {GATE} HTTP/1.1\r\nhost: mock\r\n\r\n");
        asking.write_all(request.as_bytes()).await?;
        inside.recv().await;
        Ok(Busy {
            _open: open,
            _asking: asking,
        })
    }

    /// Starts the server with nothing mounted: the health endpoint gets a 404, for the tests of
    /// the probe.
    ///
    /// The server is new. `MockServer::start` of wiremock takes one from a pool, whose servers go
    /// on listening between two tests of a binary: a request the client of an earlier test had
    /// under way was then in the record of a later one (#927). `clippy.toml` refuses it.
    pub async fn start_without_health() -> Self {
        // reqwest builds with `rustls-no-provider` (#666): a test that calls it directly, as the
        // samples of gatuno-core do, needs the provider gatuno-http installs for the app. An
        // `Err` means one is installed already.
        drop(tokio_rustls::rustls::crypto::ring::default_provider().install_default());
        Self::over(MockServer::builder().start().await).await
    }

    /// Base URI such as `http://127.0.0.1:41234`, without a trailing slash.
    #[must_use]
    pub fn uri(&self) -> String {
        self.server.uri()
    }

    /// The underlying server, used to mount stubs.
    #[must_use]
    pub const fn server(&self) -> &MockServer {
        &self.server
    }

    /// Every request the server got, in arrival order, except the client's liveness probe.
    ///
    /// The probe runs in the background of a client, so whether it has arrived by the time a
    /// test reads the record is a race; a raw count of requests is flaky (#748). Assert on this,
    /// or on [`HttpMock::requests_to`], instead.
    pub async fn requests_without_probe(&self) -> Vec<Request> {
        let mut seen = self.server.received_requests().await.unwrap_or_default();
        seen.retain(|request| request.url.path() != HEALTH_LIVENESS);
        seen
    }

    /// The requests the server got for exactly `route`, in arrival order.
    ///
    /// Asking for the liveness route itself returns the probes, for the tests of the probe.
    pub async fn requests_to(&self, route: &str) -> Vec<Request> {
        let mut seen = self.server.received_requests().await.unwrap_or_default();
        seen.retain(|request| request.url.path() == route);
        seen
    }

    /// How many requests the server got for exactly `route`.
    pub async fn request_count(&self, route: &str) -> usize {
        self.requests_to(route).await.len()
    }
}

/// The requests with a method the api does not have for their path. Dropping it fails the test that
/// sent one, also when the code under test took the 404 for an answer like any other.
#[derive(Debug, Default)]
struct WrongMethods(Arc<Mutex<Vec<String>>>);

impl WrongMethods {
    /// Answers such a request before any stub of a test, and records it here.
    fn stub(&self) -> Mock {
        Mock::given(|request: &Request| !api_allows(request.method.as_str(), request.url.path()))
            .respond_with(Refusal(Arc::clone(&self.0)))
            .with_priority(FIRST_PRIORITY)
    }
}

impl Drop for WrongMethods {
    fn drop(&mut self) {
        let seen = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        // A second panic would abort the process and hide the first.
        assert!(
            seen.is_empty() || std::thread::panicking(),
            "the api has another method for these paths: {seen:?}"
        );
    }
}

/// The answer of the api to a method it does not have for the path.
struct Refusal(Arc<Mutex<Vec<String>>>);

impl Respond for Refusal {
    fn respond(&self, request: &Request) -> ResponseTemplate {
        let sent = format!("{} {}", request.method, request.url.path());
        let seen = self.0.lock();
        seen.unwrap_or_else(PoisonError::into_inner).push(sent);
        ResponseTemplate::new(404)
    }
}

/// The answer that keeps the server busy: see [`HttpMock::busy`].
struct Gate {
    entered: UnboundedSender<()>,
    opened: Mutex<Receiver<()>>,
}

impl Respond for Gate {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        // Nobody listens when the reset was dropped half way; then the gate is open too.
        self.entered.send(()).unwrap_or(());
        let opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        // Nothing is ever sent: it ends when `Busy` is dropped.
        opened.recv().unwrap_or(());
        drop(opened);
        ResponseTemplate::new(200)
    }
}

/// The server answers nothing while this lives.
struct Busy {
    _open: Sender<()>,
    _asking: TcpStream,
}

/// Lets the server go on, when it is polled and not before.
#[expect(clippy::unused_async, reason = "the call must not release it yet")]
async fn release(busy: Busy) {
    drop(busy);
}

/// The health endpoint, answered by the stub of a test when there is one.
fn health_stub() -> Mock {
    Mock::given(method("GET"))
        .and(path(HEALTH_LIVENESS))
        .respond_with(ResponseTemplate::new(200))
        .with_priority(DEFAULT_PRIORITY)
}

/// Mounts the health stub again on a server that came with it.
async fn mount_health(server: &MockServer, health: Health) {
    match health {
        Health::Answered => server.register(health_stub()).await,
        Health::Unanswered => {}
    }
}

/// Takes the port of a dropped server, which ends on its own thread: it is free a moment later.
async fn released(address: SocketAddr) -> Result<crate::RefusedPort, crate::TestkitError> {
    let mut port = crate::RefusedPort::bind_to(address);
    let mut tries = STOP_TRIES;
    while port.is_err() && tries > 0 {
        tokio::time::sleep(STOP_PAUSE).await;
        port = crate::RefusedPort::bind_to(address);
        tries = tries.saturating_sub(1);
    }
    port
}
