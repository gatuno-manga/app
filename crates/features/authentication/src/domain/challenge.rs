//! The challenge screen (`AUTH-C9`, `AUTH-C10`): the code, the state and the port.

use std::fmt;
use std::sync::Arc;

use crate::domain::{Activity, Failure, PortFuture, Secrets};

/// The lengths the api takes (`VerifyMfaLoginDto`, `VerifyTotpCodeDto`).
const MIN_CODE: usize = 6;
const MAX_CODE: usize = 64;

/// What is wrong with a code field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeError {
    /// Nothing was typed.
    Missing,
    /// Fewer than 6 or more than 64 characters: no code has that length, and the attempt would
    /// count for the limit of the api.
    Malformed,
}

/// A TOTP or backup code, trimmed. It never prints its text.
#[derive(PartialEq, Eq)]
pub struct Code(String);

impl Code {
    /// Trims and checks what was typed.
    ///
    /// # Errors
    /// The rule it breaks.
    pub fn check(typed: &str) -> Result<Self, CodeError> {
        let text = typed.trim();
        match text.chars().count() {
            0 => Err(CodeError::Missing),
            MIN_CODE..=MAX_CODE => Ok(Self(text.to_owned())),
            _ => Err(CodeError::Malformed),
        }
    }

    /// The text. The only way to read it.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Secrets for Code {
    fn wipe(&mut self, wipe: fn(&mut String)) {
        wipe(&mut self.0);
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Code(<redacted>)")
    }
}

/// Why nobody was signed in by a code (`AUTH-C10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeFailure {
    /// There is no pending challenge: the process was restarted, or the challenge was cleared.
    /// Nothing was sent.
    NoChallenge,
    /// The time of the challenge is over: the user signs in again. The sign-in screen tells it
    /// (`Notice::ChallengeExpired`).
    Expired,
    /// The code is wrong, or was used before. The challenge stays.
    WrongCode,
    /// Any other failure; never [`Failure::InvalidCredentials`]. The challenge stays, unless the
    /// session changed. After [`Failure::NoAnswer`] the server may have used the code up, so the
    /// next try needs another one.
    Other(Failure),
}

/// How the last verify ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeOutcome {
    /// The tokens are stored and the auth state is signed in, as after a sign-in.
    SignedIn,
    /// Nobody was signed in.
    Failed(ChallengeFailure),
}

/// The state of the challenge screen. It holds neither the token nor the code.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ChallengeState {
    /// Whether a verify is running.
    pub activity: Activity,
    /// What is wrong with the code of the last verify, which was not sent.
    pub code_error: Option<CodeError>,
    /// How the last verify ended. It is there from the start when there is no challenge.
    pub outcome: Option<ChallengeOutcome>,
}

impl ChallengeState {
    /// A verify is running.
    #[must_use]
    pub fn busy() -> Self {
        Self {
            activity: Activity::Busy,
            ..Self::default()
        }
    }

    /// The code was not sent.
    #[must_use]
    pub fn invalid(error: CodeError) -> Self {
        Self {
            code_error: Some(error),
            ..Self::default()
        }
    }

    /// The verify ended.
    #[must_use]
    pub fn ended(outcome: ChallengeOutcome) -> Self {
        Self {
            outcome: Some(outcome),
            ..Self::default()
        }
    }

    /// Whether nothing is left to verify: signed in, expired, or no challenge.
    #[must_use]
    pub const fn is_over(&self) -> bool {
        matches!(
            self.outcome,
            Some(
                ChallengeOutcome::SignedIn
                    | ChallengeOutcome::Failed(
                        ChallengeFailure::NoChallenge | ChallengeFailure::Expired
                    )
            )
        )
    }
}

/// What the sign-in screen tells once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The challenge expired and the user is back on sign-in (`AUTH-C10`).
    ChallengeExpired,
}

/// Where the pending challenge is.
pub trait Challenges: Send + Sync + fmt::Debug {
    /// The challenge pending now. It touches memory only, so the main thread may call it.
    ///
    /// # Errors
    /// [`ChallengeFailure::NoChallenge`] or [`ChallengeFailure::Expired`].
    fn current(&self) -> Result<Arc<dyn PendingChallenge>, ChallengeFailure>;
}

/// One pending challenge. The token never crosses this port.
pub trait PendingChallenge: Send + Sync + fmt::Debug {
    /// Asks the server to sign in with `code`. Nothing changes until the verdict lands.
    fn verify<'port>(&'port self, code: &'port Code) -> PortFuture<'port, Box<dyn Verdict>>;

    /// Clears this challenge, and not one that came after it. It touches memory only.
    fn forget(&self);
}

/// The answer to a verify, not yet applied. Dropping it drops the answer.
pub trait Verdict: Send + fmt::Debug {
    /// Applies it: stores the tokens and clears the challenge, or clears an expired one. Once
    /// polled it runs to its end, also when the future is dropped.
    fn land(self: Box<Self>) -> PortFuture<'static, Result<(), ChallengeFailure>>;
}
