use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

/// The liveness endpoint `gatuno-http` probes at start (`endpoint::HEALTH_LIVENESS`; the testkit
/// sits below that crate, and a test of the client pins the two together).
const HEALTH_LIVENESS: &str = "/health/liveness";

/// The lowest priority of wiremock (a higher number loses), so a test that mounts its own health
/// stub is answered by that one.
const DEFAULT_PRIORITY: u8 = u8::MAX;

/// A plain-HTTP mock server on a random loopback port.
///
/// Mount stubs on [`HttpMock::server`]; unmatched requests get a 404, except `GET
/// /health/liveness`, which answers 200 at the lowest priority so a client built over the mock
/// stays reachable (#653). [`HttpMock::start_without_health`] leaves it out. The
/// server stops when the fixture is dropped, and wiremock verifies the
/// expectations of every mounted stub at that point.
#[derive(Debug)]
pub struct HttpMock {
    server: MockServer,
}

impl HttpMock {
    /// Starts the server with the health endpoint answering 200. A stub a test mounts for the
    /// same path wins over it.
    pub async fn start() -> Self {
        let this = Self::start_without_health().await;
        Mock::given(method("GET"))
            .and(path(HEALTH_LIVENESS))
            .respond_with(ResponseTemplate::new(200))
            .with_priority(DEFAULT_PRIORITY)
            .mount(&this.server)
            .await;
        this
    }

    /// [`HttpMock::start`] on a port the test chose, for a server that "comes back" at the
    /// address a client already holds: the test reserves a port, drops the listener while the
    /// server is "down", and binds it again here.
    pub async fn start_on(listener: std::net::TcpListener) -> Self {
        drop(tokio_rustls::rustls::crypto::ring::default_provider().install_default());
        let server = MockServer::builder().listener(listener).start().await;
        let this = Self { server };
        Mock::given(method("GET"))
            .and(path(HEALTH_LIVENESS))
            .respond_with(ResponseTemplate::new(200))
            .with_priority(DEFAULT_PRIORITY)
            .mount(&this.server)
            .await;
        this
    }

    /// Starts the server with nothing mounted: the health endpoint gets a 404, for the tests of
    /// the probe.
    pub async fn start_without_health() -> Self {
        // reqwest builds with `rustls-no-provider` (#666): a test that calls it directly, as the
        // samples of gatuno-core do, needs the provider gatuno-http installs for the app. An
        // `Err` means one is installed already.
        drop(tokio_rustls::rustls::crypto::ring::default_provider().install_default());
        Self {
            server: MockServer::start().await,
        }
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
