//! The answer to a request: status, headers and the body bytes as sent.

use bytes::Bytes;
use http::{HeaderMap, StatusCode};

use crate::transport::WireResponse;

/// A 2xx response. The body is never decoded: a `Content-Encoding` the server set is still on
/// the headers and the body is the bytes it sent.
#[derive(Debug, Clone)]
pub struct Response {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl Response {
    pub(crate) fn new(wire: WireResponse) -> Self {
        Self {
            status: wire.status,
            headers: wire.headers,
            body: wire.body,
        }
    }

    /// The status.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.status
    }

    /// The headers.
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.headers
    }

    /// The body bytes.
    #[must_use]
    pub const fn body(&self) -> &Bytes {
        &self.body
    }
}
