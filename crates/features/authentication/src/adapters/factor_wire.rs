//! The wire of `/auth/mfa/*`, as the api sends it to a mobile client.
//!
//! The api tells its refusals apart by the text only: they have no `code`. The text is read here
//! and goes no further. The texts are of `AuthService.verifyMfaAndCompleteSignIn`
//! (`auth.service.ts`) and of `MfaService` (`mfa.service.ts`).

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerOrigin};
use gatuno_http::Response;
use gatuno_session::{Credentials, Token};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::adapters::wire::{accepted, json_of, tokens_in};
use crate::domain::{
    BackupCodes, ChallengeFailure, Code, Failure, MfaFailure, SetupKey, TotpStatus,
};

/// The start of what a 401 says of a challenge token that is expired, malformed or of another
/// purpose. The api does not tell these apart; each means a new sign-in.
const BAD_CHALLENGE: &str = "Invalid MFA challenge token";
/// What a 401 says when the account of the challenge was deleted.
const NO_USER: &str = "User not found";
/// What the guard of a signed-in route says of an access token it refuses (`JwtAuthGuard`).
const BAD_ACCESS: &str = "Unauthorized";
/// How an authenticator link starts. The shell opens the link, so nothing else is taken.
const LINK_START: &str = "otpauth://totp/";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Login<'text> {
    mfa_token: &'text str,
    code: &'text str,
}

#[derive(Serialize)]
struct Typed<'text> {
    code: &'text str,
}

/// The body of `verify-login`.
pub(super) fn login_body(token: &Token, code: &Code) -> Result<Bytes, Failure> {
    let (mfa_token, code) = (token.expose(), code.expose());
    let body = Login { mfa_token, code };
    json_of(&body, mfa_token.len().saturating_add(code.len()))
}

/// The body of `verify-setup` and `disable`.
pub(super) fn code_body(code: &Code) -> Result<Bytes, Failure> {
    let code = code.expose();
    json_of(&Typed { code }, code.len())
}

/// What a 400 or a 401 is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    /// The code: wrong, used before (`TOTP code already used`), or of a length the api does not
    /// take (400 with a list of texts, from its validation).
    Code,
    /// The challenge token.
    Challenge,
    /// The access token.
    Access,
}

#[derive(Deserialize)]
struct Said {
    message: Value,
}

fn refusal_of(response: &Response) -> Option<Refusal> {
    let status = response.status().as_u16();
    let said: Said = serde_json::from_slice(response.body()).ok()?;
    match (status, said.message) {
        (400, Value::Array(_)) => Some(Refusal::Code),
        (401, Value::String(text)) => Some(refused(&text)),
        _ => None,
    }
}

fn refused(text: &str) -> Refusal {
    match text {
        BAD_ACCESS => Refusal::Access,
        NO_USER => Refusal::Challenge,
        _ if text.starts_with(BAD_CHALLENGE) => Refusal::Challenge,
        _ => Refusal::Code,
    }
}

/// What the answer to `verify-login` from `origin` says.
pub(super) fn login_in(
    response: Response,
    origin: &ServerOrigin,
) -> Result<Credentials, ChallengeFailure> {
    match refusal_of(&response) {
        Some(Refusal::Code) => Err(ChallengeFailure::WrongCode),
        Some(Refusal::Challenge) => Err(ChallengeFailure::Expired),
        Some(Refusal::Access) | None => accepted(response, Failure::Unexpected)
            .and_then(|response| tokens_in(response.body(), origin).ok_or(Failure::Unexpected))
            .map_err(ChallengeFailure::Other),
    }
}

/// A 2xx answer to a request of the settings page that `read` understands. A 401 that is not
/// about a code is about the access token.
fn answered<T>(response: Response, read: fn(&[u8]) -> Option<T>) -> Result<T, Failure> {
    let response = accepted(response, Failure::Failed(ErrorCode::Unauthorized))?;
    read(response.body()).ok_or(Failure::Unexpected)
}

/// [`answered`] for a request with a code.
fn answered_to_code<T>(response: Response, read: fn(&[u8]) -> Option<T>) -> Result<T, MfaFailure> {
    if refusal_of(&response) == Some(Refusal::Code) {
        return Err(MfaFailure::WrongCode);
    }
    answered(response, read).map_err(MfaFailure::Other)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    totp_enabled: Value,
    backup_codes_remaining: u32,
}

fn read_status(body: &[u8]) -> Option<TotpStatus> {
    let status: Status = serde_json::from_slice(body).ok()?;
    let backup_codes = status.backup_codes_remaining;
    let factor_on = status.totp_enabled.as_bool()?;
    let enabled = TotpStatus::Enabled { backup_codes };
    Some(if factor_on {
        enabled
    } else {
        TotpStatus::Disabled
    })
}

/// What the answer to `status` says.
pub(super) fn status_in(response: Response) -> Result<TotpStatus, MfaFailure> {
    answered(response, read_status).map_err(MfaFailure::Other)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    secret: String,
    otpauth_uri: String,
}

fn read_setup(body: &[u8]) -> Option<SetupKey> {
    let setup: Setup = serde_json::from_slice(body).ok()?;
    let usable = !setup.secret.is_empty() && setup.otpauth_uri.starts_with(LINK_START);
    usable.then_some(SetupKey {
        secret: setup.secret,
        link: setup.otpauth_uri,
    })
}

/// What the answer to `setup` says.
pub(super) fn setup_in(response: Response) -> Result<SetupKey, MfaFailure> {
    answered(response, read_setup).map_err(MfaFailure::Other)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Enabled {
    enabled: Value,
    backup_codes: Vec<String>,
}

fn read_codes(body: &[u8]) -> Option<BackupCodes> {
    let answer: Enabled = serde_json::from_slice(body).ok()?;
    let usable = answer.enabled == true && !answer.backup_codes.is_empty();
    usable.then_some(BackupCodes(answer.backup_codes))
}

/// What the answer to `verify-setup` says.
pub(super) fn codes_in(response: Response) -> Result<BackupCodes, MfaFailure> {
    answered_to_code(response, read_codes)
}

#[derive(Deserialize)]
struct Disabled {
    enabled: Value,
}

fn read_disabled(body: &[u8]) -> Option<()> {
    let answer: Disabled = serde_json::from_slice(body).ok()?;
    (answer.enabled == false).then_some(())
}

/// What the answer to `disable` says.
pub(super) fn disabled_in(response: Response) -> Result<(), MfaFailure> {
    answered_to_code(response, read_disabled)
}
