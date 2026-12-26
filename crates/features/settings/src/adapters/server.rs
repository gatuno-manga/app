//! The host of the server, over `http`.

use std::sync::Arc;

use gatuno_http::Http;

use crate::domain::Server;

/// The port over the base URL of the client.
#[derive(Debug, Clone)]
pub struct HttpServer {
    http: Arc<Http>,
}

impl HttpServer {
    /// The port over `http`.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }
}

impl Server for HttpServer {
    fn host(&self) -> Option<String> {
        let origin = self.http.base_url()?.origin().as_str();
        // An origin is a scheme, a host and a port, and nothing else.
        origin.split_once("://").map(|(_, host)| host.to_owned())
    }
}
