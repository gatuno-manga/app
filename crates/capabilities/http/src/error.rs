//! What a request can fail with, and the error code each failure maps to.

use std::time::Duration;

use gatuno_core::ErrorCode;

/// Why a request failed. [`HttpError::code`] is what crosses to the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HttpError {
    /// A server path was requested and no base URL is set. Nothing was sent.
    #[error("no server")]
    NoServer,
    /// The session ended or changed user while the request ran; its result was dropped.
    #[error("the result belongs to an older session")]
    Stale,
    /// The request got a 401 and the refresh was refused, or there was no session left to
    /// refresh. The app tier signs out.
    #[error("the session ended")]
    SessionEnded,
    /// The target or a header is not valid. Nothing was sent.
    #[error("invalid request")]
    InvalidRequest,
    /// The server answered with a status outside 2xx. A GraphQL answer of status 200 that the
    /// throttler refused is a 429 here.
    #[error("status {status}")]
    Status {
        /// The HTTP status.
        status: u16,
        /// The code the status maps to.
        code: ErrorCode,
        /// The wait a 429 asked for, `None` when it named none. It can be longer than a request
        /// waits by itself, and is a day at most, so adding it to an instant cannot overflow.
        wait: Option<Duration>,
    },
    /// The server could not be reached.
    #[error("offline")]
    Offline,
    /// The connection broke or timed out after it opened.
    #[error("transient failure")]
    Transient,
    /// The verifier refused the server's certificate.
    #[error("untrusted certificate")]
    Tls,
    /// The response body passed the limit of [`crate::RequestBuilder::max_body`].
    #[error("response too large")]
    TooLarge,
    /// A redirect chain did not end.
    #[error("too many redirects")]
    TooManyRedirects,
    /// A redirect was not followed: it led to another origin of a request that stays on one, or
    /// from https to http.
    #[error("redirect refused")]
    RedirectRefused,
    /// A redirect from `http://host` to `https://host` of the same host was not followed by a
    /// request that stays on its origin. `port` is the one of the https target, `None` for the
    /// default.
    #[error("redirect to https refused")]
    UpgradeRefused {
        /// The port of the https target.
        port: Option<u16>,
    },
    /// The total deadline of the request passed.
    #[error("deadline exceeded")]
    DeadlineExceeded,
    /// The server answered a GraphQL call with a list of errors. Any data beside them is
    /// dropped, unless the call was [`crate::Http::graphql_partial`].
    #[error("the GraphQL answer lists errors")]
    Graphql,
    /// The server answered 2xx with a body that is not the answer asked for.
    #[error("malformed response")]
    Malformed,
}

impl HttpError {
    /// The error code of this failure.
    #[must_use]
    pub const fn code(self) -> ErrorCode {
        match self {
            Self::NoServer => ErrorCode::NoServer,
            Self::Stale | Self::SessionEnded => ErrorCode::SessionEnded,
            Self::InvalidRequest | Self::TooLarge => ErrorCode::Validation,
            Self::Status { code, .. } => code,
            Self::Offline => ErrorCode::Offline,
            Self::Transient | Self::DeadlineExceeded => ErrorCode::Transient,
            Self::Tls => ErrorCode::Tls,
            Self::TooManyRedirects | Self::Graphql | Self::Malformed => ErrorCode::ServerError,
            // A refused redirect fails like a chain that did not end.
            Self::RedirectRefused | Self::UpgradeRefused { .. } => Self::TooManyRedirects.code(),
        }
    }

    /// The failure for a status outside 2xx.
    pub(crate) const fn from_status(status: u16, wait: Option<Duration>) -> Self {
        let code = match status {
            401 => ErrorCode::Unauthorized,
            403 => ErrorCode::NoAccess,
            404 => ErrorCode::NotFound,
            429 => ErrorCode::TooManyRequests,
            400..=499 => ErrorCode::Validation,
            _ => ErrorCode::ServerError,
        };
        Self::Status { status, code, wait }
    }
}

/// [`crate::Http::set_base_url`] was called when a base URL is already set. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the base URL is already set")]
pub struct BaseUrlAlreadySet;

/// The HTTP client could not be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the HTTP client could not be built")]
pub struct BuildError;
