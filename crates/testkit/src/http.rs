use wiremock::MockServer;

/// A plain-HTTP mock server on a random loopback port.
///
/// Mount stubs on [`HttpMock::server`]; unmatched requests get a 404. The
/// server stops when the fixture is dropped, and wiremock verifies the
/// expectations of every mounted stub at that point.
#[derive(Debug)]
pub struct HttpMock {
    server: MockServer,
}

impl HttpMock {
    /// Starts the server.
    pub async fn start() -> Self {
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
}
