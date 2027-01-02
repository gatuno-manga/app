//! The answer to a request: status, headers and the body bytes as sent.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::RequestScope;
use gatuno_session::Session;
use http::{HeaderMap, StatusCode};

use crate::error::HttpError;
use crate::throttle::wait_named;
use crate::transport::{Opened, WireResponse};

/// A 2xx response, or one of any status for [`crate::RequestBuilder::any_status`].
///
/// The body is never decoded: a `Content-Encoding` the server set is still on the headers and
/// the body is the bytes it sent.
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

    /// The longest wait the `Retry-After` headers name, the ones of the api's named limits
    /// included, in seconds or as a date.
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        wait_named(&self.headers)
    }

    /// The body bytes.
    #[must_use]
    pub const fn body(&self) -> &Bytes {
        &self.body
    }
}

/// A 2xx response whose body is read chunk by chunk. The bytes are the ones the server sent, not
/// decoded, so their count is the `Content-Length` the headers declare when they declare one.
///
/// The session's (generation, user id) is captured when the request starts; a chunk read after
/// the session ended or changed user fails with [`HttpError::Stale`] and gives nothing.
#[derive(Debug)]
pub struct Download {
    opened: Opened,
    session: Arc<Session>,
    scope: RequestScope,
}

impl Download {
    pub(crate) const fn new(opened: Opened, session: Arc<Session>, scope: RequestScope) -> Self {
        Self {
            opened,
            session,
            scope,
        }
    }

    /// The status.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.opened.status
    }

    /// The headers.
    #[must_use]
    pub const fn headers(&self) -> &HeaderMap {
        &self.opened.headers
    }

    /// The next part of the body, `None` at its clean end. Each wait is bounded by the receive
    /// timeout of the request.
    ///
    /// # Errors
    /// [`HttpError::Transient`] when the connection breaks or a part is later than the receive
    /// timeout, so the body ended before its end; [`HttpError::Stale`] when the session of the
    /// request is over.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, HttpError> {
        self.ensure_current()?;
        let next = self.opened.chunk().await;
        self.ensure_current()?;
        next.map_err(HttpError::from)
    }

    fn ensure_current(&self) -> Result<(), HttpError> {
        self.scope
            .is_current(&self.session.scope())
            .then_some(())
            .ok_or(HttpError::Stale)
    }
}
