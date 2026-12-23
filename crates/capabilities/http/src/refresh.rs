//! The refresh call, which URLs take part in the retry after a 401, and the retry's way into
//! the session.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_session::{RefreshError, RefreshOutcome, RefreshPort, RefreshedTokens, Session, Token};
use http::header::{CONTENT_TYPE, COOKIE, REFERER, RETRY_AFTER};
use http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::constants::{
    CLIENT_PLATFORM, CLIENT_PLATFORM_HEADER, DEVICE_ID_HEADER, REFERER as REFERER_VALUE, endpoint,
};
use crate::error::HttpError;
use crate::reachability::Link;
use crate::transport::{SentRequest, TransportFailure, WireResponse};

/// URLs that get no bearer token and are never refreshed for (`AUTH-C16`), by the end of the
/// path. Object storage is excluded too. Both are matched on [`below_base`].
const WITHOUT_BEARER: [&str; 4] = [
    endpoint::SIGN_IN,
    endpoint::SIGN_UP,
    endpoint::AUTH_REFRESH,
    endpoint::MFA_VERIFY_LOGIN,
];
/// A 401 of these means a wrong code, and a retry would spend a second attempt (`AUTH-C17`).
const WITHOUT_RETRY: [&str; 2] = [endpoint::MFA_TOTP_VERIFY_SETUP, endpoint::MFA_TOTP_DISABLE];

/// The cookie the api reads the refresh token from.
const REFRESH_COOKIE: &str = "refreshToken=";
/// The `code` of the 409 that says another refresh holds the server's lock (`AUTH-C15`).
const IN_PROGRESS: &str = "REFRESH_IN_PROGRESS";
/// The wait before the retry of a 409 that names none, and the longest one taken.
const DEFAULT_RETRY_AFTER: Duration = Duration::from_secs(1);
const MAX_RETRY_AFTER: Duration = Duration::from_secs(5);

/// The path of `url` after the base path, which is taken off only at a segment boundary. A URL
/// of the server outside the base path keeps its whole path.
fn below_base<'url>(url: &'url Url, base: &ServerAddress) -> &'url str {
    url.path()
        .strip_prefix(base.base_path())
        .filter(|rest| rest.starts_with('/'))
        .unwrap_or_else(|| url.path())
}

fn ends_with_one_of(path: &str, endpoints: &[&str]) -> bool {
    endpoints.iter().any(|end| path.ends_with(end))
}

/// Whether the session's access token goes to this URL of the server.
#[must_use]
pub fn carries_bearer(url: &Url, base: &ServerAddress) -> bool {
    let path = below_base(url, base);
    !path.contains(endpoint::S3_PREFIX) && !ends_with_one_of(path, &WITHOUT_BEARER)
}

/// Whether a 401 from this URL of the server is refreshed and retried.
#[must_use]
pub fn retries_after_401(url: &Url, base: &ServerAddress) -> bool {
    !ends_with_one_of(below_base(url, base), &WITHOUT_RETRY)
}

/// Makes sure the access token of `origin` is no longer `refused`, refreshing when it still is.
///
/// It runs on its own task: a caller that is cancelled must not cancel a refresh, because the
/// server has rotated the refresh token by the time the answer is saved.
///
/// # Errors
/// [`HttpError::SessionEnded`] when the refresh was refused or there is no session,
/// [`HttpError::Tls`] when the certificate was refused, [`HttpError::Transient`] for every
/// other failure.
pub async fn renew(
    session: Arc<Session>,
    origin: ServerOrigin,
    refused: Token,
) -> Result<(), HttpError> {
    let flight = tokio::spawn(refresh_unless_replaced(session, origin, refused));
    flight
        .await
        .map_err(|_| HttpError::Transient)?
        .map_err(failure_of)
}

/// Nothing to do when another refresh has already replaced the refused token.
async fn refresh_unless_replaced(
    session: Arc<Session>,
    origin: ServerOrigin,
    refused: Token,
) -> Result<(), RefreshError> {
    if session.access_token_for(&origin) != Some(refused) {
        return Ok(());
    }
    session.refresh().await
}

const fn failure_of(error: RefreshError) -> HttpError {
    match error {
        RefreshError::SessionEnded | RefreshError::SignedOut => HttpError::SessionEnded,
        RefreshError::Untrusted => HttpError::Tls,
        RefreshError::Transient | RefreshError::Store(_) => HttpError::Transient,
    }
}

/// The refresh port over this client's transport. It bypasses the client, so it carries no
/// bearer token and no cookie jar, and its 401 starts no other refresh.
#[derive(Debug)]
pub struct HttpRefresh {
    link: Arc<Link>,
    device_id: String,
}

impl HttpRefresh {
    pub(crate) const fn new(link: Arc<Link>, device_id: String) -> Self {
        Self { link, device_id }
    }

    fn request(&self, base: &ServerAddress, token: &Token) -> Option<SentRequest> {
        Some(SentRequest {
            method: Method::POST,
            url: Url::parse(&format!("{base}{}", endpoint::AUTH_REFRESH)).ok()?,
            headers: self.headers(token)?,
            body: Some(Bytes::from_static(b"{}")),
        })
    }

    fn headers(&self, token: &Token) -> Option<HeaderMap> {
        let mut cookie = HeaderValue::from_str(&[REFRESH_COOKIE, token.expose()].concat()).ok()?;
        cookie.set_sensitive(true);
        let mut device = HeaderValue::from_str(&self.device_id).ok()?;
        device.set_sensitive(true);
        Some(HeaderMap::from_iter([
            (COOKIE, cookie),
            (HeaderName::from_static(DEVICE_ID_HEADER), device),
            (
                HeaderName::from_static(CLIENT_PLATFORM_HEADER),
                HeaderValue::from_static(CLIENT_PLATFORM),
            ),
            (CONTENT_TYPE, HeaderValue::from_static("application/json")),
            (REFERER, HeaderValue::from_static(REFERER_VALUE)),
        ]))
    }

    async fn ask(&self, base: &ServerAddress, token: &Token) -> Asked {
        match self.request(base, token) {
            Some(request) => self.link.ask_server(base.origin(), request).await,
            None => Ok(None),
        }
    }

    /// One call, and a second one after the wait the server asks for on a held lock.
    async fn answer(&self, base: &ServerAddress, token: &Token) -> Asked {
        let first = self.ask(base, token).await?;
        match first.as_ref().and_then(wait_of) {
            Some(wait) => after(wait, self.ask(base, token)).await,
            None => Ok(first),
        }
    }
}

async fn after<T>(wait: Duration, next: impl Future<Output = T>) -> T {
    tokio::time::sleep(wait).await;
    next.await
}

#[async_trait::async_trait]
impl RefreshPort for HttpRefresh {
    async fn refresh(&self, origin: &ServerOrigin, refresh_token: &Token) -> RefreshOutcome {
        let base = self.link.base.get().filter(|base| base.origin() == origin);
        let Some(base) = base else {
            return RefreshOutcome::Transient;
        };
        match self.answer(base, refresh_token).await {
            Ok(Some(wire)) => outcome_of(&wire),
            Ok(None) => RefreshOutcome::Transient,
            Err(failure) => failure_outcome(failure),
        }
    }
}

/// What a failed call means for the session: only a refused certificate is told apart. The
/// server being unreachable, a connection that broke and an answer over the size limit keep the
/// tokens and may pass.
const fn failure_outcome(failure: TransportFailure) -> RefreshOutcome {
    match failure {
        TransportFailure::Tls => RefreshOutcome::Untrusted,
        TransportFailure::Offline | TransportFailure::Transient | TransportFailure::TooLarge => {
            RefreshOutcome::Transient
        }
    }
}

/// The answer of one call: the transport failure, or `None` when no answer of the server came.
type Asked = Result<Option<WireResponse>, TransportFailure>;

fn json_of(wire: &WireResponse) -> Value {
    serde_json::from_slice(&wire.body).unwrap_or(Value::Null)
}

/// How long to wait before asking again, for a 409 that says a refresh is in progress.
fn wait_of(wire: &WireResponse) -> Option<Duration> {
    let held = wire.status == StatusCode::CONFLICT
        && json_of(wire).get("code").and_then(Value::as_str) == Some(IN_PROGRESS);
    held.then(|| retry_after(&wire.headers))
}

/// `Retry-After` in seconds, capped; the default when it is absent or is not a number.
fn retry_after(headers: &HeaderMap) -> Duration {
    headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok()?.trim().parse().ok())
        .map_or(DEFAULT_RETRY_AFTER, Duration::from_secs)
        .min(MAX_RETRY_AFTER)
}

fn outcome_of(wire: &WireResponse) -> RefreshOutcome {
    match wire.status {
        StatusCode::UNAUTHORIZED => RefreshOutcome::Refused,
        StatusCode::FORBIDDEN if is_api_refusal(&json_of(wire)) => RefreshOutcome::Refused,
        status if status.is_success() => {
            renewed(&json_of(wire)).map_or(RefreshOutcome::Transient, RefreshOutcome::Renewed)
        }
        _ => RefreshOutcome::Transient,
    }
}

/// The api's error body of a 403. Anything else comes from a proxy, a firewall or a portal.
fn is_api_refusal(body: &Value) -> bool {
    body.get("statusCode").and_then(Value::as_u64) == Some(403)
        && body
            .get("message")
            .is_some_and(|message| !message.is_null())
}

fn token_of(body: &Value, field: &str) -> Option<Token> {
    body.get(field)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(Token::new)
}

fn renewed(body: &Value) -> Option<RefreshedTokens> {
    Some(RefreshedTokens {
        access: token_of(body, "accessToken")?,
        refresh: token_of(body, "refreshToken")?,
    })
}

/// The `extensions.code` the api gives a refused token.
const UNAUTHENTICATED: &str = "UNAUTHENTICATED";

#[derive(Debug, Deserialize)]
struct Refusals {
    errors: Option<Vec<Refusal>>,
}

#[derive(Debug, Deserialize)]
struct Refusal {
    extensions: Option<Extensions>,
}

impl Refusal {
    fn is_unauthenticated(&self) -> bool {
        let code = self
            .extensions
            .as_ref()
            .and_then(|extensions| extensions.code.as_deref());
        code == Some(UNAUTHENTICATED)
    }
}

#[derive(Debug, Deserialize)]
struct Extensions {
    code: Option<String>,
}

/// Whether a 2xx answer says the access token was refused: an `errors` entry whose
/// `extensions.code` is `UNAUTHENTICATED`, which is how the api's GraphQL guards answer (the
/// HTTP status stays 200).
#[must_use]
pub fn is_unauthenticated(body: &[u8]) -> bool {
    let listed: Option<Refusals> = Some(body)
        .filter(|bytes| body_is_object(bytes))
        .and_then(|bytes| serde_json::from_slice(bytes).ok());
    listed
        .and_then(|answer| answer.errors)
        .is_some_and(|errors| errors.iter().any(Refusal::is_unauthenticated))
}

fn body_is_object(body: &[u8]) -> bool {
    body.trim_ascii_start().first() == Some(&b'{')
}
