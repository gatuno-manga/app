//! The builder a caller fills in and sends.

use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{RequestScope, Waiting};
use http::{HeaderMap, HeaderName, HeaderValue, Method};

use crate::client::Http;
use crate::error::HttpError;
use crate::response::{Download, Response};
use crate::throttle::Repeats;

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
    /// Where a redirect may lead.
    pub(crate) reach: Reach,
    /// Whether the session's credentials are sent.
    pub(crate) credentials: Credentials,
    /// Whether a redirect from https to http is followed.
    pub(crate) downgrade: Downgrade,
    /// The time the whole request may take, redirects and body included.
    pub(crate) deadline: Option<Duration>,
    /// Which answers are a response.
    pub(crate) accepts: Accepts,
    /// Whether it is sent again after "too many requests".
    pub(crate) repeats: Repeats,
    /// How long it waits for those repeats.
    pub(crate) waiting: Waiting,
    /// The only session the request may be sent in, when the caller names one.
    pub(crate) scope: Option<RequestScope>,
    /// Whether the request is a read although its method does not say so.
    pub(crate) effect: Effect,
}

/// What a request does on the server, as far as its method does not say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// What the method says (the default).
    OfMethod,
    /// It changes nothing, as a `POST` that only reads.
    Read,
}

/// Which statuses [`RequestBuilder::send`] answers with a response.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accepts {
    /// 2xx; any other is [`HttpError::Status`] (the default).
    Success,
    /// Every status.
    Any,
}

/// Where the redirects of a request may lead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// To any http(s) URL (the default).
    Anywhere,
    /// Only to the origin (scheme, host, port) the request was sent to.
    SameOrigin,
}

/// Which credentials a request carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Credentials {
    /// The origin rule: the bearer token, cookies and device id go to the server origin, and a
    /// 401 is refreshed and retried, as is a 403 to a read whose token was at its end (the
    /// default).
    Session,
    /// None: not the bearer token, the cookies, the device id nor any the caller set, and a 401
    /// refreshes nothing, whatever the origin.
    Bare,
}

/// Whether a redirect from https to http is followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Downgrade {
    /// Refused with [`HttpError::RedirectRefused`] (the default).
    Refused,
    /// Followed.
    Allowed,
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
                reach: Reach::Anywhere,
                credentials: Credentials::Session,
                downgrade: Downgrade::Refused,
                deadline: None,
                accepts: Accepts::Success,
                repeats: Repeats::WhenThrottled,
                waiting: Waiting::Full,
                scope: None,
                effect: Effect::OfMethod,
            },
        }
    }

    /// Says that the request changes nothing, for a `POST` that only reads on a route a guest can
    /// use: a 403 to a token at its end then refreshes and sends it again, as for a `GET` (#946).
    #[must_use]
    pub const fn reading(mut self) -> Self {
        self.spec.effect = Effect::Read;
        self
    }

    /// Reads an `UNAUTHENTICATED` error in the body of a 2xx answer as a 401.
    #[must_use]
    pub(crate) const fn refusal_in_body(mut self) -> Self {
        self.spec.refusal = Refusal::StatusOrBody;
        self
    }

    /// Sends the request once: one that is refused with "too many requests" fails at once, with the
    /// wait the server named. It is for a caller that waits by its own rule, as the downloads do for all of
    /// their requests together (#945).
    #[must_use]
    pub const fn once(self) -> Self {
        self.repeats(Repeats::Never)
    }

    /// How long the request waits while the server answers "too many requests" (#973).
    #[must_use]
    pub const fn waiting(mut self, waiting: Waiting) -> Self {
        self.spec.waiting = waiting;
        self
    }

    /// Whether the request is sent again when the server answers "too many requests".
    #[must_use]
    pub(crate) const fn repeats(mut self, repeats: Repeats) -> Self {
        self.spec.repeats = repeats;
        self
    }

    /// Follows a redirect only inside the origin the request was sent to. One to another
    /// origin (scheme, host or port) is not followed and [`RequestBuilder::send`] fails with
    /// [`HttpError::RedirectRefused`]. It is for probes of an address the user typed.
    #[must_use]
    pub const fn same_origin_only(mut self) -> Self {
        self.spec.reach = Reach::SameOrigin;
        self
    }

    /// Sends no credentials, also to the server origin: no bearer token, cookies, device id or
    /// header of the caller that names one, and a 401 is not refreshed. It is for probes.
    #[must_use]
    pub const fn bare(mut self) -> Self {
        self.spec.credentials = Credentials::Bare;
        self
    }

    /// Follows a redirect from https to http, which is refused by default. Combined with
    /// [`RequestBuilder::same_origin_only`] it is a no-op: a change of scheme is a change of
    /// origin and is refused first.
    #[must_use]
    pub const fn allow_downgrade(mut self) -> Self {
        self.spec.downgrade = Downgrade::Allowed;
        self
    }

    /// Limits the whole request to `total`: every redirect, a refresh and its retry, the waits
    /// after "too many requests", and the body. A wait that would end after it is not made. When it runs out, [`RequestBuilder::send`] fails with
    /// [`HttpError::DeadlineExceeded`]. [`RequestBuilder::send_stream`] ends at the head: the
    /// caller bounds the body it reads.
    #[must_use]
    pub const fn deadline(mut self, total: Duration) -> Self {
        self.spec.deadline = Some(total);
        self
    }

    /// Makes [`RequestBuilder::send`] answer with the [`Response`] of a status outside 2xx too,
    /// in place of [`HttpError::Status`], for a caller that reads it. A 429 is
    /// sent again first, as for every request. That includes a 401 whose token could not be refreshed for a transient reason; a
    /// refused refresh is still [`HttpError::SessionEnded`]. A 403 to a token at its end that could
    /// not be refreshed is not answered: the failure is the one of the refresh. It does not change [`RequestBuilder::send_stream`].
    #[must_use]
    pub const fn any_status(mut self) -> Self {
        self.spec.accepts = Accepts::Any;
        self
    }

    /// Sends the request only in the session `scope`, for a caller that decided on it under that
    /// session. Under another one nothing is sent and it fails with [`HttpError::Stale`]. The
    /// client checks it on the scope the request runs in, so there is no gap between the two.
    #[must_use]
    pub fn for_scope(mut self, scope: &RequestScope) -> Self {
        self.spec.scope = Some(scope.clone());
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
    /// read. A 429 is not sent again: the failure has the wait, and the caller holds.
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
