//! The probe of a server address (#402), used by first set-up and by the server change (#572).

use std::cmp::Ordering;
use std::fmt;
use std::time::Duration;

use gatuno_core::ServerAddress;
use gatuno_http::{Http, HttpError, Response, endpoint};
use serde_json::Value;

/// The most bytes of liveness answer the probe reads.
const MAX_ANSWER: u64 = 64 * 1024;

/// The most time a probe takes in all, redirects and body included.
const DEADLINE: Duration = Duration::from_secs(15);

/// An api version: `major.minor.patch`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ApiVersion {
    /// The major number.
    pub major: u32,
    /// The minor number.
    pub minor: u32,
    /// The patch number.
    pub patch: u32,
}

impl ApiVersion {
    /// A version from its three numbers.
    #[must_use]
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Reads `1.18.1` or `v1.18.1`. A pre-release or build suffix (`-rc.1`, `+sha`) is ignored,
    /// so a release candidate counts as its release. `None` for anything else.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let numbers = text.split(['-', '+']).next()?;
        let mut parts = numbers.split('.');
        let version = Self::new(
            number(parts.next()?)?,
            number(parts.next()?)?,
            number(parts.next()?)?,
        );
        parts.next().is_none().then_some(version)
    }
}

fn number(part: &str) -> Option<u32> {
    (!part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| part.parse().ok())
        .flatten()
}

impl fmt::Display for ApiVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Why a probe failed (`WELC-G3`). No message crosses the FFI: Kotlin maps each case to a
/// string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProbeError {
    /// The address is empty or malformed. Nothing was sent.
    #[error("invalid URL")]
    InvalidUrl,
    /// The server did not answer: no route, a refused connection, a timeout or a gateway error.
    #[error("unreachable")]
    Unreachable,
    /// Something answered, and it is not the liveness endpoint of a Gatuno server.
    #[error("not a Gatuno server")]
    NotGatunoServer,
    /// The certificate of the server is not trusted.
    #[error("untrusted certificate")]
    Tls,
    /// The address answered with a redirect that the probe does not follow (the pin is strict:
    /// a saved address never comes from a hop). The redirect is to another host or to http.
    #[error("redirected")]
    Redirected,
    /// `http://host` was redirected to `https://host` (a reverse proxy). The shell can suggest
    /// the same address with https; `port` is the one the redirect named, `None` for the default.
    #[error("redirected to https")]
    RedirectedToHttps {
        /// The port of the https address.
        port: Option<u16>,
    },
    /// The server answered and its api is older than the minimum.
    #[error("server too old")]
    ServerTooOld,
}

/// Probes `text`: validates it, asks `<address>/health/liveness` and checks the api version.
///
/// The request is the full-URL request of `http` to the candidate. It does not change the base
/// URL of `http` and works while `http` has none. It is bare (no credentials, also to the
/// configured server's origin, and no refresh of a 401), stays on the origin it was sent to (a
/// redirect to another origin or to http is not followed) and has a total deadline.
/// A failed probe changes nothing.
///
/// The liveness answer is a JSON object whose `version` field is the api version as text
/// (`"1.18.1"`). A server whose answer is a JSON object without a readable `version` predates
/// the field and counts as too old.
///
/// # Errors
///
/// [`ProbeError`]: `InvalidUrl` before any request is sent.
pub async fn probe(
    http: &Http,
    text: &str,
    minimum: ApiVersion,
) -> Result<ServerAddress, ProbeError> {
    let address = ServerAddress::new(text).map_err(|_| ProbeError::InvalidUrl)?;
    let answer = ask_liveness(http, &address).await.map_err(failure_of)?;
    if answer.status().as_u16() != 200 {
        return Err(ProbeError::NotGatunoServer);
    }
    let body: Value =
        serde_json::from_slice(answer.body()).map_err(|_| ProbeError::NotGatunoServer)?;
    let object = body.as_object().ok_or(ProbeError::NotGatunoServer)?;
    let version = object
        .get("version")
        .and_then(Value::as_str)
        .and_then(ApiVersion::parse);
    match version.map(|version| version.cmp(&minimum)) {
        Some(Ordering::Less) | None => Err(ProbeError::ServerTooOld),
        Some(Ordering::Equal | Ordering::Greater) => Ok(address),
    }
}

/// The liveness request: bare, pinned to the origin typed and bounded in time and size.
async fn ask_liveness(http: &Http, address: &ServerAddress) -> Result<Response, HttpError> {
    http.get(&format!("{address}{}", endpoint::HEALTH_LIVENESS))
        .same_origin_only()
        .bare()
        .deadline(DEADLINE)
        .max_body(MAX_ANSWER)
        .send()
        .await
}

const fn failure_of(error: HttpError) -> ProbeError {
    match error {
        // A gateway error means the server behind it does not answer.
        HttpError::Offline
        | HttpError::Transient
        | HttpError::DeadlineExceeded
        | HttpError::Status {
            status: 502..=504, ..
        } => ProbeError::Unreachable,
        HttpError::Tls => ProbeError::Tls,
        HttpError::RedirectRefused => ProbeError::Redirected,
        HttpError::UpgradeRefused { port } => ProbeError::RedirectedToHttps { port },
        HttpError::InvalidRequest => ProbeError::InvalidUrl,
        // The rest cannot come from a liveness probe of a full URL, or says the answer is not
        // the one of a Gatuno server.
        HttpError::NoServer
        | HttpError::Stale
        | HttpError::SessionEnded
        | HttpError::Status { .. }
        | HttpError::TooLarge
        | HttpError::TooManyRedirects
        | HttpError::Graphql
        | HttpError::Malformed => ProbeError::NotGatunoServer,
    }
}
