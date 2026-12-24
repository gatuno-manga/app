//! The builder a caller fills in and sends.

use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, HeaderName, HeaderValue, Method};

use crate::client::Http;
use crate::error::HttpError;
use crate::response::{Download, Response};

/// Where a request goes: a path of the server, or a full URL.
#[derive(Debug, Clone)]
pub enum Target {
    /// A path such as `/books`, joined to the server origin.
    Path(String),
    /// A full URL, sent as it is. It gets credentials only when it is the server origin.
    Url(String),
}

/// The timeouts of one request that needs more time than the client's own (`SYNC-O6`), such as
/// an upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// How long sending the request may take.
    pub send: Duration,
    /// How long the client waits for the answer, and then for each next part of it.
    pub receive: Duration,
}

/// A target starting with `/` is a path, anything else is a full URL.
fn target_of(text: &str) -> Target {
    if text.starts_with('/') {
        Target::Path(text.to_owned())
    } else {
        Target::Url(text.to_owned())
    }
}

/// Everything about a request except the credentials, which the client adds.
#[derive(Debug, Clone)]
pub struct Spec {
    pub(crate) method: Method,
    pub(crate) target: Target,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Option<Bytes>,
    /// The most bytes of response body to read, if limited.
    pub(crate) max_body: Option<u64>,
    /// The timeouts of this request, when it has its own.
    pub(crate) timeouts: Option<Timeouts>,
    /// The first thing wrong with the request, reported by `send`.
    pub(crate) failure: Option<HttpError>,
    /// Where a refused access token shows.
    pub(crate) refusal: Refusal,
}

/// Where the server says an access token was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// In the status: a 401.
    Status,
    /// In the status, or as an `UNAUTHENTICATED` error in the body of a 2xx answer, which is how
    /// a GraphQL answer says it (see `crate::graphql`).
    StatusOrBody,
}

fn parse_header(name: &str, value: &str) -> Result<(HeaderName, HeaderValue), HttpError> {
    let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| HttpError::InvalidRequest)?;
    let value = HeaderValue::from_str(value).map_err(|_| HttpError::InvalidRequest)?;
    Ok((name, value))
}

fn set_header(spec: &mut Spec, name: &str, value: &str) {
    match parse_header(name, value) {
        Ok((key, content)) => spec.headers.insert(key, content).map_or((), drop),
        Err(error) => spec.failure = Some(error),
    }
}

/// A request being built. Nothing is sent until [`RequestBuilder::send`].
#[derive(Debug)]
pub struct RequestBuilder<'client> {
    http: &'client Http,
    spec: Spec,
}

impl<'client> RequestBuilder<'client> {
    pub(crate) fn new(http: &'client Http, method: Method, target: &str) -> Self {
        Self {
            http,
            spec: Spec {
                method,
                target: target_of(target),
                headers: HeaderMap::new(),
                body: None,
                max_body: None,
                timeouts: None,
                failure: None,
                refusal: Refusal::Status,
            },
        }
    }

    /// Reads an `UNAUTHENTICATED` error in the body of a 2xx answer as a 401.
    #[must_use]
    pub(crate) const fn refusal_in_body(mut self) -> Self {
        self.spec.refusal = Refusal::StatusOrBody;
        self
    }

    /// Sets a header. One that is not valid makes [`RequestBuilder::send`] fail with
    /// [`HttpError::InvalidRequest`].
    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        set_header(&mut self.spec, name, value);
        self
    }

    /// Sets the body.
    #[must_use]
    pub fn body(mut self, body: impl Into<Bytes>) -> Self {
        self.spec.body = Some(body.into());
        self
    }

    /// Limits the response body to `bytes`. A response that declares or reaches more is not
    /// read to the end, and [`RequestBuilder::send`] fails with [`HttpError::TooLarge`].
    #[must_use]
    pub const fn max_body(mut self, bytes: u64) -> Self {
        self.spec.max_body = Some(bytes);
        self
    }

    /// Gives the request its own timeouts in place of the client's: `send` to send it and
    /// `receive` to wait for the answer, then for each next part of the body. The client cannot
    /// tell when the request has gone out, so the answer must start within the sum of the two.
    /// A wait that runs out fails with [`HttpError::Transient`].
    #[must_use]
    pub const fn timeouts(mut self, send: Duration, receive: Duration) -> Self {
        self.spec.timeouts = Some(Timeouts { send, receive });
        self
    }

    /// Sends the request.
    ///
    /// # Errors
    /// [`HttpError`]; [`HttpError::code`] is the error code of the failure.
    pub async fn send(self) -> Result<Response, HttpError> {
        self.spec.failure.map_or(Ok(()), Err)?;
        self.http.execute(self.spec).await
    }

    /// Sends the request and returns when the status and the headers are in, with the body left
    /// to [`Download::chunk`]. It is for a body too large to hold in memory. The same rules as
    /// [`RequestBuilder::send`] apply, except [`RequestBuilder::max_body`], which a stream does
    /// not have: a request with a `max_body` set fails with [`HttpError::InvalidRequest`], and
    /// the caller counts the bytes it takes. A status outside 2xx fails here and the body is not
    /// read.
    ///
    /// # Errors
    /// [`HttpError`]; [`HttpError::code`] is the error code of the failure.
    pub async fn send_stream(self) -> Result<Download, HttpError> {
        self.spec.failure.map_or(Ok(()), Err)?;
        self.spec
            .max_body
            .map_or(Ok(()), |_| Err(HttpError::InvalidRequest))?;
        self.http.execute_stream(self.spec).await
    }
}
