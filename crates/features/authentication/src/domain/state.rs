//! The states of the two screens and the outcomes of a submit.

use std::time::Duration;

use gatuno_core::ErrorCode;

use crate::domain::input::{SignInErrors, SignUpErrors};

/// Whether a submit is running.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// The form can be submitted.
    #[default]
    Idle,
    /// A submit runs; another one is ignored.
    Busy,
}

/// Why a submit failed (`AUTH-G3`). It never holds what the server wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The server knows no such account, or the password is wrong. The api does not tell the
    /// app which in a way that is stable, so neither does this.
    InvalidCredentials,
    /// Too many attempts.
    RateLimited {
        /// How long the server asked to wait, when it said.
        wait: Option<Duration>,
    },
    /// The server refused the values (400). For a sign-up that passed the checks of the form
    /// this is an email that already has an account.
    Rejected,
    /// The server cannot be reached (`AUTH-O1`): nothing was sent.
    Offline,
    /// The request went out and no answer came: the wait ran out, the connection broke, or a
    /// gateway gave up on the server. What the server did is not known.
    NoAnswer,
    /// The server answered something that is not an answer of the api.
    Unexpected,
    /// The device's secure storage lost its key while the tokens were stored: nobody is signed
    /// in. Another try can succeed.
    NotStored,
    /// A sign-out, a sign-in as another user or a newer attempt came first, so the answer was
    /// dropped.
    Superseded,
    /// Any other failure, with its shared code: an untrusted certificate, a failing server, no server
    /// set.
    Failed(ErrorCode),
}

/// How the last submit of sign-in ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInOutcome {
    /// The tokens are stored and the auth state is signed in.
    SignedIn,
    /// The server asks for a second factor. The challenge is held by this crate; nothing is
    /// stored and the auth state did not change (`AUTH-C8`).
    MfaRequired,
    /// Nobody was signed in.
    Failed(Failure),
}

/// How the last submit of sign-up ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignUpOutcome {
    /// The account exists and the user is signed in (`AUTH-C3`).
    SignedIn,
    /// The account exists and its sign-in asks for a second factor.
    MfaRequired,
    /// No account is known to have been created. It is never [`Failure::NoAnswer`].
    Failed(Failure),
    /// No answer came to the creation, so the account may exist or not. No sign-in was sent.
    Unconfirmed,
    /// The account was created and the sign-in after it failed: the user signs in with it, for
    /// another sign-up would be refused.
    AccountCreated(Failure),
}

/// The state of the sign-in screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SignInState {
    /// Whether a submit is running.
    pub activity: Activity,
    /// The field errors of the last submit.
    pub errors: SignInErrors,
    /// How the last submit ended; `None` while one runs, before the first, and when the form
    /// was not sent. It stays until the next submit.
    pub outcome: Option<SignInOutcome>,
}

impl SignInState {
    /// A submit is running.
    #[must_use]
    pub fn busy() -> Self {
        Self {
            activity: Activity::Busy,
            ..Self::default()
        }
    }

    /// The form was not sent.
    #[must_use]
    pub fn invalid(errors: SignInErrors) -> Self {
        Self {
            errors,
            ..Self::default()
        }
    }

    /// The submit ended.
    #[must_use]
    pub fn ended(outcome: SignInOutcome) -> Self {
        Self {
            outcome: Some(outcome),
            ..Self::default()
        }
    }
}

/// The state of the sign-up screen.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SignUpState {
    /// Whether a submit is running.
    pub activity: Activity,
    /// The field errors of the last submit.
    pub errors: SignUpErrors,
    /// How the last submit ended, as in [`SignInState::outcome`].
    pub outcome: Option<SignUpOutcome>,
}

impl SignUpState {
    /// A submit is running.
    #[must_use]
    pub fn busy() -> Self {
        Self {
            activity: Activity::Busy,
            ..Self::default()
        }
    }

    /// The form was not sent.
    #[must_use]
    pub fn invalid(errors: SignUpErrors) -> Self {
        Self {
            errors,
            ..Self::default()
        }
    }

    /// The submit ended.
    #[must_use]
    pub fn ended(outcome: SignUpOutcome) -> Self {
        Self {
            outcome: Some(outcome),
            ..Self::default()
        }
    }
}
