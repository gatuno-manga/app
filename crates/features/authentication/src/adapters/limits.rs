//! The limits of every request of this crate.

use std::time::Duration;

use gatuno_core::{ErrorCode, ServerAddress, ServerOrigin};
use gatuno_http::{Http, RequestBuilder};

use crate::domain::Failure;

/// How long sending a request may take, the connection included; the client gives a connection
/// that does not open the same time.
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a request waits for its answer. A small server can take many seconds to hash a
/// password, and giving up on a sign-up leaves the user not knowing whether the account exists.
const RECEIVE_TIMEOUT: Duration = Duration::from_secs(20);
/// The most one request may take, so a server that sends its answer in drops cannot keep the
/// screen busy. A sign-up sends two requests, one after the other, so it takes twice this at most.
const DEADLINE: Duration = Duration::from_secs(30);
/// More than any answer of these routes.
const MAX_ANSWER: u64 = 65_536;

/// `request` as this crate sends it: JSON, inside the limits, and answered with any status. It
/// stays on the origin of the server: a redirect must not carry a password, a code or a challenge
/// token to another host.
pub(super) fn bounded(request: RequestBuilder<'_>) -> RequestBuilder<'_> {
    request
        .header("content-type", "application/json")
        .same_origin_only()
        .max_body(MAX_ANSWER)
        .timeouts(SEND_TIMEOUT, RECEIVE_TIMEOUT)
        .deadline(DEADLINE)
        .any_status()
}

/// The origin the tokens of an answer belong to.
pub(super) fn origin_of(http: &Http) -> Result<&ServerOrigin, Failure> {
    http.base_url()
        .map(ServerAddress::origin)
        .ok_or(Failure::Failed(ErrorCode::NoServer))
}
