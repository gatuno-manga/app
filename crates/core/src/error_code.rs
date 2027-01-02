//! The error codes more than one crate returns.

/// The shared, closed set of error codes. Kotlin maps each to a string resource and never
/// shows the code itself.
///
/// An error only one crate can produce is an enum in that crate instead. A variant added here
/// needs its mapping in `gatuno-ffi` and its string in both languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum ErrorCode {
    /// The server cannot be reached and nothing is saved to answer from.
    #[error("offline")]
    Offline,
    /// A failure that may pass if tried again.
    #[error("transient failure")]
    Transient,
    /// The request needs a signed-in user.
    #[error("unauthorized")]
    Unauthorized,
    /// The server knows what was asked for and does not let this account, or a guest, have it.
    #[error("no access")]
    NoAccess,
    /// The session ended and the user must sign in again.
    #[error("session ended")]
    SessionEnded,
    /// The server or the app rejected the input.
    #[error("validation failed")]
    Validation,
    /// The server asked the app to slow down.
    #[error("too many requests")]
    TooManyRequests,
    /// The server failed.
    #[error("server error")]
    ServerError,
    /// The thing asked for does not exist.
    #[error("not found")]
    NotFound,
    /// The app is switching to another server.
    #[error("changing server")]
    ChangingServer,
    /// No server URL is set yet.
    #[error("no server")]
    NoServer,
    /// The server's certificate is not trusted.
    #[error("untrusted certificate")]
    Tls,
}
