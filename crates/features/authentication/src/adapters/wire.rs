//! The wire of `POST /auth/signin` and `POST /auth/signup`, as the api sends it to a mobile
//! client.

use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerOrigin};
use gatuno_http::{HttpError, Response};
use gatuno_session::{Credentials, Token};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::adapters::desk::Answer;
use crate::domain::{Account, Failure};

/// Where the wait of a 429 is. The throttler of the api names its limits, and puts the name of
/// the one that was passed in the header; a proxy in front of it uses the plain one.
const WAIT_HEADERS: [&str; 4] = [
    "retry-after",
    "retry-after-short",
    "retry-after-medium",
    "retry-after-long",
];

/// The longest wait reported. The api blocks for a minute; a larger value comes from a proxy or
/// is wrong, and the screen must not count down for days.
const MAX_WAIT: Duration = Duration::from_secs(3600);

#[derive(Serialize)]
struct Body<'text> {
    email: &'text str,
    password: &'text str,
}

/// The JSON body of both requests.
pub(super) fn body_of(account: &Account) -> Result<Bytes, Failure> {
    let body = Body {
        email: account.email(),
        password: account.expose_password(),
    };
    let typed = account
        .email()
        .len()
        .saturating_add(account.expose_password().len());
    json_of(&body, typed)
}

/// `body` as JSON, whose texts are `typed` bytes long together. There is room for all of it with
/// each byte escaped (`\u001f`), so it never moves and leaves no copy. Its memory is zeroed when
/// the client drops it.
pub(super) fn json_of(body: &impl Serialize, typed: usize) -> Result<Bytes, Failure> {
    let room = typed.saturating_mul(6).saturating_add(64);
    let mut json = Zeroizing::new(Vec::with_capacity(room));
    serde_json::to_writer(&mut *json, body).map_err(|_| Failure::Unexpected)?;
    Ok(Bytes::from_owner(json))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tokens {
    access_token: String,
    refresh_token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Required {
    mfa_required: Value,
    mfa_token: String,
}

fn token(text: String) -> Option<Token> {
    let token = Token::new(text);
    (!token.expose().is_empty()).then_some(token)
}

fn challenge_in(body: &[u8]) -> Option<Answer> {
    let required: Required = serde_json::from_slice(body).ok()?;
    let held = token(required.mfa_token)?;
    (required.mfa_required == true).then_some(Answer::Challenge(held))
}

/// The tokens in a 2xx answer from `origin`.
pub(super) fn tokens_in(body: &[u8], origin: &ServerOrigin) -> Option<Credentials> {
    let tokens: Tokens = serde_json::from_slice(body).ok()?;
    let (access, refresh) = (token(tokens.access_token)?, token(tokens.refresh_token)?);
    Some(Credentials::new(origin.clone(), access, refresh))
}

/// What a 2xx answer to a sign-in from `origin` says. Anything the api does not send, as the
/// page of a captive portal, is unexpected.
pub(super) fn answer_in(body: &[u8], origin: &ServerOrigin) -> Result<Answer, Failure> {
    challenge_in(body)
        .or_else(|| tokens_in(body, origin).map(Answer::Tokens))
        .ok_or(Failure::Unexpected)
}

/// Whether a 2xx answer to a sign-up says the account exists: the api answers with its tokens,
/// which are not used. The page of a captive portal created nothing.
pub(super) fn created_in(body: &[u8], origin: &ServerOrigin) -> Result<(), Failure> {
    tokens_in(body, origin).map(drop).ok_or(Failure::Unexpected)
}

/// The response when it is 2xx, else what its status says. `refused` is what a 401 means. A
/// gateway that gave up on the server says nothing about what the server did.
pub(super) fn accepted(response: Response, refused: Failure) -> Result<Response, Failure> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        401 => Err(refused),
        400 | 422 => Err(Failure::Rejected),
        429 => Err(Failure::RateLimited {
            wait: wait_of(&response),
        }),
        502 | 504 => Err(Failure::NoAnswer),
        500..=599 => Err(Failure::Failed(ErrorCode::ServerError)),
        _ => Err(Failure::Unexpected),
    }
}

/// The longest wait the answer names, in whole seconds and at most [`MAX_WAIT`].
fn wait_of(response: &Response) -> Option<Duration> {
    let seconds = |name: &&str| {
        let value = response.headers().get(*name)?.to_str().ok()?;
        value.trim().parse().ok().map(Duration::from_secs)
    };
    WAIT_HEADERS
        .iter()
        .filter_map(seconds)
        .max()
        .map(|wait| wait.min(MAX_WAIT))
}

/// What a request with no answer says.
pub(super) const fn failure_of(error: HttpError) -> Failure {
    match error {
        HttpError::Offline => Failure::Offline,
        HttpError::Stale | HttpError::SessionEnded => Failure::Superseded,
        HttpError::Transient | HttpError::DeadlineExceeded => Failure::NoAnswer,
        HttpError::Tls | HttpError::NoServer => Failure::Failed(error.code()),
        _ => Failure::Unexpected,
    }
}
