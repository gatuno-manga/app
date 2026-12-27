//! `UniFFI` bindings of the `gatuno-authentication` crate.
//!
//! The screens of sign-in and sign-up (#406): [`Authentication::open_sign_in`] and
//! [`Authentication::open_sign_up`] build an object that takes no input and holds the field
//! errors, whether a submit runs and the last outcome in one state, with a stream and one submit
//! command. No message string crosses, and nothing here has a field for a token: an MFA-required
//! outcome is a bare variant, and the challenge stays in the crate (`AUTH-C8`).
//!
//! The two screens of the second factor (#411) are the same: [`Authentication::open_mfa_challenge`]
//! and [`Authentication::open_mfa_settings`]. The TOTP secret, the authenticator link and the
//! backup codes are in no record, because the generated Kotlin `toString()` would print them: the
//! state says that they are there, and [`MfaSettingsScreen`] hands each out by a call of its own.
//! Kotlin keeps none of them in a data class, a saved state or a log.
//!
//! What the screens read from the state:
//!
//! - `activity` is `Busy` while a submit runs; a submit sent then is ignored (`AUTH-C6`);
//! - a field error is under its field, and nothing was sent when there is one (`AUTH-C2`,
//!   `AUTH-C4`);
//! - `outcome` stays until the next submit, so a late subscriber sees it: the screen acts on
//!   `SignedIn` and `MfaRequired` once.

use std::sync::Arc;

use gatuno_authentication::domain as model;
use gatuno_authentication::{MfaChallenge, MfaSettings, SignIn, SignUp};
use gatuno_core::ErrorCode;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `authentication` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Authentication {
    inner: gatuno_authentication::Authentication,
    gate: Gate,
}

impl Feature for Authentication {
    /// Over the session, the client and the runtime its submits run on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_authentication::Wiring {
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_authentication::Authentication::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl Authentication {
    /// The screen of the sign-in destination. It takes no input and returns at once; the caller
    /// closes it when the screen leaves the back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_sign_in(&self) -> Result<Arc<SignInScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(SignInScreen {
            screen: self.inner.open_sign_in(),
            gate: self.gate.clone(),
        }))
    }

    /// The screen of the sign-up destination, as [`Authentication::open_sign_in`].
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_sign_up(&self) -> Result<Arc<SignUpScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(SignUpScreen {
            screen: self.inner.open_sign_up(),
            gate: self.gate.clone(),
        }))
    }

    /// The screen of the MFA challenge destination, for the challenge that is pending now. It
    /// takes no input and returns at once. The caller closes it when the screen leaves the back
    /// stack, which clears the challenge.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_mfa_challenge(&self) -> Result<Arc<MfaChallengeScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(MfaChallengeScreen {
            screen: self.inner.open_mfa_challenge(),
            gate: self.gate.clone(),
        }))
    }

    /// The screen of the MFA settings destination. It takes no input, returns at once and starts
    /// to read the status.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_mfa_settings(&self) -> Result<Arc<MfaSettingsScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(MfaSettingsScreen {
            screen: self.inner.open_mfa_settings(),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of sign-in. Kotlin gets it from [`Authentication`] and closes it when the
/// screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct SignInScreen {
    screen: SignIn,
    gate: Gate,
}

#[uniffi::export]
impl SignInScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<SignInState, ErrorCode> {
        self.gate.enter()?;
        Ok(SignInState::from(self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn SignInStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingSignIn {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, SignInSink(listener))
    }

    /// Checks the fields and signs in. It returns at once: the state says how it goes. While a
    /// submit runs it does nothing.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn submit(&self, email: String, password: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.submit(model::SignInInput { email, password });
        Ok(())
    }

    /// Takes the notice the screen tells once (`AUTH-C10`): the next call answers `None`, on any
    /// sign-in screen. The screen calls it each time it is shown.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn take_notice(&self) -> Result<Option<SignInNotice>, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.take_notice().map(SignInNotice::from))
    }

    /// Ends a running submit and drops its answer; every later submit does nothing. An answer
    /// already being stored stays stored. Not named `close`: that would collide with `close()`
    /// of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        // First: a refused gate must not keep a secret in memory.
        self.screen.close();
        self.gate.enter()
    }
}

/// The screen object of sign-up. Kotlin gets it from [`Authentication`] and closes it when the
/// screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct SignUpScreen {
    screen: SignUp,
    gate: Gate,
}

#[uniffi::export]
impl SignUpScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<SignUpState, ErrorCode> {
        self.gate.enter()?;
        Ok(SignUpState::from(self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn SignUpStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingSignUp {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, SignUpSink(listener))
    }

    /// Checks the fields, creates the account and signs in with the same values. It returns at
    /// once: the state says how it goes. While a submit runs it does nothing.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::too_many_arguments,
        reason = "a record would print the passwords in its Kotlin toString()"
    )]
    pub fn submit(
        &self,
        email: String,
        password: String,
        confirmation: String,
    ) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.submit(model::SignUpInput {
            email,
            password,
            confirmation,
        });
        Ok(())
    }

    /// Ends a running submit and drops its answer; every later submit does nothing. An answer
    /// already being stored stays stored. Not named `close`: that would collide with `close()`
    /// of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        // First: a refused gate must not keep a secret in memory.
        self.screen.close();
        self.gate.enter()
    }
}

/// Whether a submit is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FormActivity {
    /// The form can be submitted.
    Idle,
    /// A submit runs; another one is ignored.
    Busy,
}

impl From<model::Activity> for FormActivity {
    fn from(value: model::Activity) -> Self {
        match value {
            model::Activity::Idle => Self::Idle,
            model::Activity::Busy => Self::Busy,
        }
    }
}

/// What is wrong with the email field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EmailFieldError {
    /// Nothing was typed.
    Missing,
    /// It is not an email address.
    Malformed,
}

impl From<model::EmailError> for EmailFieldError {
    fn from(value: model::EmailError) -> Self {
        match value {
            model::EmailError::Missing => Self::Missing,
            model::EmailError::Malformed => Self::Malformed,
        }
    }
}

/// What is wrong with the password of sign-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum PasswordFieldError {
    /// Nothing was typed.
    Missing,
    /// Fewer than 8 characters: the api refuses it before it looks for the account.
    TooShort,
}

impl From<model::PasswordError> for PasswordFieldError {
    fn from(value: model::PasswordError) -> Self {
        match value {
            model::PasswordError::Missing => Self::Missing,
            model::PasswordError::TooShort => Self::TooShort,
        }
    }
}

/// The first rule the password of a sign-up breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum NewPasswordFieldError {
    /// Nothing was typed.
    Missing,
    /// Fewer than 8 characters.
    TooShort,
    /// No letter A to Z.
    NoUppercase,
    /// No letter a to z.
    NoLowercase,
    /// No digit 0 to 9.
    NoDigit,
    /// No symbol.
    NoSymbol,
}

impl From<model::NewPasswordError> for NewPasswordFieldError {
    fn from(value: model::NewPasswordError) -> Self {
        match value {
            model::NewPasswordError::Missing => Self::Missing,
            model::NewPasswordError::TooShort => Self::TooShort,
            model::NewPasswordError::NoUppercase => Self::NoUppercase,
            model::NewPasswordError::NoLowercase => Self::NoLowercase,
            model::NewPasswordError::NoDigit => Self::NoDigit,
            model::NewPasswordError::NoSymbol => Self::NoSymbol,
        }
    }
}

/// What is wrong with the repeated password.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ConfirmationFieldError {
    /// Nothing was typed.
    Missing,
    /// It is not the password.
    Mismatch,
}

impl From<model::ConfirmationError> for ConfirmationFieldError {
    fn from(value: model::ConfirmationError) -> Self {
        match value {
            model::ConfirmationError::Missing => Self::Missing,
            model::ConfirmationError::Mismatch => Self::Mismatch,
        }
    }
}

/// Why a submit failed. The screen maps it to a string resource (`AUTH-G3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SignInFailure {
    /// No such account, or a wrong password.
    InvalidCredentials,
    /// Too many attempts.
    RateLimited {
        /// How many seconds the server asked to wait, when it said.
        wait_seconds: Option<u64>,
    },
    /// The server refused the values. For a sign-up this is an email that already has an
    /// account.
    Rejected,
    /// The server cannot be reached: nothing was sent.
    Offline,
    /// The request went out and no answer came, so what the server did is not known. Another try
    /// can succeed.
    NoAnswer,
    /// The server answered something that is not an answer of the api.
    Unexpected,
    /// The device's secure storage lost its key: nobody is signed in. Another try can succeed.
    NotStored,
    /// A sign-out, a sign-in as another user or a newer attempt came first, so the answer was
    /// dropped.
    Superseded,
    /// Any other failure, with its shared code.
    Failed {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::Failure> for SignInFailure {
    fn from(failure: model::Failure) -> Self {
        match failure {
            model::Failure::InvalidCredentials => Self::InvalidCredentials,
            model::Failure::RateLimited { wait } => Self::RateLimited {
                wait_seconds: wait.map(|wait| wait.as_secs()),
            },
            model::Failure::Rejected => Self::Rejected,
            model::Failure::Offline => Self::Offline,
            model::Failure::NoAnswer => Self::NoAnswer,
            model::Failure::Unexpected => Self::Unexpected,
            model::Failure::NotStored => Self::NotStored,
            model::Failure::Superseded => Self::Superseded,
            model::Failure::Failed(code) => Self::Failed { code },
        }
    }
}

/// How the last submit of sign-in ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SignInOutcome {
    /// The user is signed in.
    SignedIn,
    /// The server asks for a second factor: the screen opens the challenge.
    MfaRequired,
    /// Nobody was signed in.
    Failed {
        /// Why.
        failure: SignInFailure,
    },
}

impl From<model::SignInOutcome> for SignInOutcome {
    fn from(outcome: model::SignInOutcome) -> Self {
        match outcome {
            model::SignInOutcome::SignedIn => Self::SignedIn,
            model::SignInOutcome::MfaRequired => Self::MfaRequired,
            model::SignInOutcome::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
        }
    }
}

/// How the last submit of sign-up ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SignUpOutcome {
    /// The account exists and the user is signed in.
    SignedIn,
    /// The account exists and its sign-in asks for a second factor.
    MfaRequired,
    /// No account is known to have been created. It is never `NoAnswer`.
    Failed {
        /// Why.
        failure: SignInFailure,
    },
    /// No answer came to the creation, so the account may exist or not: the user tries to sign in
    /// first. Another sign-up is refused when the account exists.
    Unconfirmed,
    /// The account was created and the sign-in after it failed: the user goes to sign-in, for
    /// another sign-up would be refused.
    AccountCreated {
        /// Why the sign-in failed.
        failure: SignInFailure,
    },
}

impl From<model::SignUpOutcome> for SignUpOutcome {
    fn from(outcome: model::SignUpOutcome) -> Self {
        match outcome {
            model::SignUpOutcome::SignedIn => Self::SignedIn,
            model::SignUpOutcome::MfaRequired => Self::MfaRequired,
            model::SignUpOutcome::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
            model::SignUpOutcome::Unconfirmed => Self::Unconfirmed,
            model::SignUpOutcome::AccountCreated(failure) => Self::AccountCreated {
                failure: failure.into(),
            },
        }
    }
}

/// The state of the sign-in screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SignInState {
    /// Whether a submit is running.
    pub activity: FormActivity,
    /// What is wrong with the email.
    pub email_error: Option<EmailFieldError>,
    /// What is wrong with the password.
    pub password_error: Option<PasswordFieldError>,
    /// How the last submit ended; `None` before the first, while one runs and when a field
    /// error kept it from being sent.
    pub outcome: Option<SignInOutcome>,
}

impl From<model::SignInState> for SignInState {
    fn from(state: model::SignInState) -> Self {
        Self {
            activity: state.activity.into(),
            email_error: state.errors.email.map(EmailFieldError::from),
            password_error: state.errors.password.map(PasswordFieldError::from),
            outcome: state.outcome.map(SignInOutcome::from),
        }
    }
}

/// Who is told the state of the sign-in screen. A call returns at once and never calls the
/// accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait SignInStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: SignInState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct SignInSink(Arc<dyn SignInStateListener>);

impl Listener for SignInSink {
    type Value = SignInState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingSignIn {
    state: watch::Receiver<model::SignInState>,
}

impl Watched for WatchingSignIn {
    type Value = SignInState;

    fn current(&self) -> SignInState {
        SignInState::from(*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<SignInState> {
        self.state.changed().await.ok()?;
        Some(SignInState::from(*self.state.borrow_and_update()))
    }
}

/// The state of the sign-up screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SignUpState {
    /// Whether a submit is running.
    pub activity: FormActivity,
    /// What is wrong with the email.
    pub email_error: Option<EmailFieldError>,
    /// The first rule the password breaks.
    pub password_error: Option<NewPasswordFieldError>,
    /// What is wrong with the repeated password.
    pub confirmation_error: Option<ConfirmationFieldError>,
    /// How the last submit ended; `None` before the first, while one runs and when a field
    /// error kept it from being sent.
    pub outcome: Option<SignUpOutcome>,
}

impl From<model::SignUpState> for SignUpState {
    fn from(state: model::SignUpState) -> Self {
        Self {
            activity: state.activity.into(),
            email_error: state.errors.email.map(EmailFieldError::from),
            password_error: state.errors.password.map(NewPasswordFieldError::from),
            confirmation_error: state.errors.confirmation.map(ConfirmationFieldError::from),
            outcome: state.outcome.map(SignUpOutcome::from),
        }
    }
}

/// Who is told the state of the sign-up screen. A call returns at once and never calls the
/// accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait SignUpStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: SignUpState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct SignUpSink(Arc<dyn SignUpStateListener>);

impl Listener for SignUpSink {
    type Value = SignUpState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingSignUp {
    state: watch::Receiver<model::SignUpState>,
}

impl Watched for WatchingSignUp {
    type Value = SignUpState;

    fn current(&self) -> SignUpState {
        SignUpState::from(*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<SignUpState> {
        self.state.changed().await.ok()?;
        Some(SignUpState::from(*self.state.borrow_and_update()))
    }
}

/// What the sign-in screen tells once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SignInNotice {
    /// The MFA challenge expired, so the user signs in again.
    ChallengeExpired,
}

impl From<model::Notice> for SignInNotice {
    fn from(notice: model::Notice) -> Self {
        match notice {
            model::Notice::ChallengeExpired => Self::ChallengeExpired,
        }
    }
}

/// The screen object of the MFA challenge. Kotlin gets it from [`Authentication`] and closes it
/// when the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct MfaChallengeScreen {
    screen: MfaChallenge,
    gate: Gate,
}

#[uniffi::export]
impl MfaChallengeScreen {
    /// The state now. With no pending challenge the first one says so.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<MfaChallengeState, ErrorCode> {
        self.gate.enter()?;
        Ok(MfaChallengeState::from(self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn MfaChallengeStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingChallenge {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, ChallengeSink(listener))
    }

    /// Trims and checks the code, a TOTP or a backup code, and signs in with it. It returns at
    /// once: the state says how it goes. It does nothing while a verify runs and once the
    /// challenge is over.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn verify(&self, code: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.verify(code);
        Ok(())
    }

    /// Ends a running verify, drops its answer and clears the pending challenge. An answer
    /// already being stored stays stored. Not named `close`: that would collide with `close()`
    /// of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        // First: a refused gate must not keep a secret in memory.
        self.screen.close();
        self.gate.enter()
    }
}

/// The screen object of the MFA settings. Kotlin gets it from [`Authentication`] and closes it
/// when the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct MfaSettingsScreen {
    screen: MfaSettings,
    gate: Gate,
}

#[uniffi::export]
impl MfaSettingsScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<MfaSettingsState, ErrorCode> {
        self.gate.enter()?;
        Ok(MfaSettingsState::from(self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn MfaSettingsStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingSettings {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, SettingsSink(listener))
    }

    /// The TOTP secret while the phase is `Setup`, `None` otherwise: a state can be older than
    /// this call. It is a secret: never log it or save it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn setup_secret(&self) -> Result<Option<String>, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.setup_secret())
    }

    /// The `otpauth://` link that hands the secret to an authenticator app, as
    /// [`MfaSettingsScreen::setup_secret`].
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn authenticator_link(&self) -> Result<Option<String>, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.authenticator_link())
    }

    /// The backup codes while the phase is `BackupCodes`, empty otherwise. They are secrets:
    /// never log them or save them.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn backup_codes(&self) -> Result<Vec<String>, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.backup_codes())
    }

    /// Reads the status again when the phase is `Unavailable`.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Starts a set-up from the status, to enable the second factor. While it is on this does
    /// nothing: `reconfigure` is for that.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn begin_setup(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.begin_setup();
        Ok(())
    }

    /// Confirms the set-up with the code the authenticator app shows.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn confirm_setup(&self, code: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.confirm_setup(code);
        Ok(())
    }

    /// Leaves the set-up. It does nothing while a code is being confirmed.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn cancel_setup(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.cancel_setup();
        Ok(())
    }

    /// The user has saved the backup codes: they are wiped and the status is read again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn codes_saved(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.codes_saved();
        Ok(())
    }

    /// Turns the second factor off with a TOTP or backup code.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn disable(&self, code: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.disable(code);
        Ok(())
    }

    /// Turns the second factor off with a TOTP or backup code, then starts a set-up. It stays off
    /// until the new set-up is confirmed, also when the set-up cannot start: the screen says so
    /// first.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn reconfigure(&self, code: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.reconfigure(code);
        Ok(())
    }

    /// Ends the request that runs and wipes the secret and the codes, also when it fails; every later command does
    /// nothing. The server may still do what it was asked. Not named `close`: that would collide
    /// with `close()` of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        // First: a refused gate must not keep a secret in memory.
        self.screen.close();
        self.gate.enter()
    }
}

/// What is wrong with a code field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MfaCodeFieldError {
    /// Nothing was typed.
    Missing,
    /// No code has that length. It was not sent.
    Malformed,
}

impl From<model::CodeError> for MfaCodeFieldError {
    fn from(error: model::CodeError) -> Self {
        match error {
            model::CodeError::Missing => Self::Missing,
            model::CodeError::Malformed => Self::Malformed,
        }
    }
}

/// Why a code signed nobody in (`AUTH-C10`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MfaChallengeFailure {
    /// There is no pending challenge: the screen asks for back.
    NoChallenge,
    /// The challenge expired: the screen asks for back, and the sign-in screen tells it.
    Expired,
    /// A wrong code, or one that was used before.
    WrongCode,
    /// Any other failure, never `InvalidCredentials`. The user can try again; after `NoAnswer`
    /// with another code, for the server may have used this one up.
    Other {
        /// Why.
        failure: SignInFailure,
    },
}

impl From<model::ChallengeFailure> for MfaChallengeFailure {
    fn from(failure: model::ChallengeFailure) -> Self {
        match failure {
            model::ChallengeFailure::NoChallenge => Self::NoChallenge,
            model::ChallengeFailure::Expired => Self::Expired,
            model::ChallengeFailure::WrongCode => Self::WrongCode,
            model::ChallengeFailure::Other(failure) => Self::Other {
                failure: failure.into(),
            },
        }
    }
}

/// How the last verify ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MfaChallengeOutcome {
    /// The user is signed in.
    SignedIn,
    /// Nobody was signed in.
    Failed {
        /// Why.
        failure: MfaChallengeFailure,
    },
}

impl From<model::ChallengeOutcome> for MfaChallengeOutcome {
    fn from(outcome: model::ChallengeOutcome) -> Self {
        match outcome {
            model::ChallengeOutcome::SignedIn => Self::SignedIn,
            model::ChallengeOutcome::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
        }
    }
}

/// The state of the MFA challenge screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MfaChallengeState {
    /// Whether a verify is running.
    pub activity: FormActivity,
    /// What is wrong with the code, which was not sent.
    pub code_error: Option<MfaCodeFieldError>,
    /// How the last verify ended; `None` before the first, while one runs and when a field error
    /// kept it from being sent. With no challenge it is there from the start.
    pub outcome: Option<MfaChallengeOutcome>,
}

impl From<model::ChallengeState> for MfaChallengeState {
    fn from(state: model::ChallengeState) -> Self {
        Self {
            activity: state.activity.into(),
            code_error: state.code_error.map(MfaCodeFieldError::from),
            outcome: state.outcome.map(MfaChallengeOutcome::from),
        }
    }
}

/// What the MFA settings page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MfaSettingsPhase {
    /// The status is being read for the first time.
    Loading,
    /// The status could not be read: `failure` says why, and `retry()` reads it again.
    Unavailable,
    /// The second factor is off.
    Disabled,
    /// The second factor is on.
    Enabled {
        /// How many backup codes are left.
        backup_codes_left: u32,
    },
    /// A set-up waits for its first code: the secret and the link can be read.
    Setup,
    /// The second factor is on and its backup codes can be read, this once.
    BackupCodes,
}

impl From<model::MfaPhase> for MfaSettingsPhase {
    fn from(phase: model::MfaPhase) -> Self {
        match phase {
            model::MfaPhase::Loading => Self::Loading,
            model::MfaPhase::Unavailable => Self::Unavailable,
            model::MfaPhase::Status(model::TotpStatus::Disabled) => Self::Disabled,
            model::MfaPhase::Status(model::TotpStatus::Enabled { backup_codes }) => Self::Enabled {
                backup_codes_left: backup_codes,
            },
            model::MfaPhase::Setup => Self::Setup,
            model::MfaPhase::BackupCodes => Self::BackupCodes,
        }
    }
}

/// What the MFA settings page is doing. A command sent meanwhile is ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MfaSettingsActivity {
    /// Nothing.
    Idle,
    /// Reading the status.
    Loading,
    /// Starting a set-up, to enable or to reconfigure.
    StartingSetup,
    /// Confirming the set-up.
    ConfirmingSetup,
    /// Turning the second factor off.
    Disabling,
}

impl From<model::MfaActivity> for MfaSettingsActivity {
    fn from(activity: model::MfaActivity) -> Self {
        match activity {
            model::MfaActivity::Idle => Self::Idle,
            model::MfaActivity::Loading => Self::Loading,
            model::MfaActivity::StartingSetup => Self::StartingSetup,
            model::MfaActivity::ConfirmingSetup => Self::ConfirmingSetup,
            model::MfaActivity::Disabling => Self::Disabling,
        }
    }
}

/// Why a command of the MFA settings page failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MfaSettingsFailure {
    /// Nobody is signed in.
    NotSignedIn,
    /// A wrong code, or one that was used before.
    WrongCode,
    /// The second factor is on and nobody has seen its backup codes, because the answer with them
    /// was lost: the user reconfigures it.
    CodesNotSeen,
    /// No set-up started: the second factor was turned on elsewhere since the page read the
    /// status.
    AlreadyOn,
    /// Any other failure, never `InvalidCredentials`.
    Other {
        /// Why.
        failure: SignInFailure,
    },
}

impl From<model::MfaFailure> for MfaSettingsFailure {
    fn from(failure: model::MfaFailure) -> Self {
        match failure {
            model::MfaFailure::NotSignedIn => Self::NotSignedIn,
            model::MfaFailure::WrongCode => Self::WrongCode,
            model::MfaFailure::CodesNotSeen => Self::CodesNotSeen,
            model::MfaFailure::AlreadyOn => Self::AlreadyOn,
            model::MfaFailure::Other(failure) => Self::Other {
                failure: failure.into(),
            },
        }
    }
}

/// The state of the MFA settings page. It holds no secret (see the module).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct MfaSettingsState {
    /// What the page shows.
    pub phase: MfaSettingsPhase,
    /// What it is doing.
    pub activity: MfaSettingsActivity,
    /// What is wrong with the code of the last command, which was not sent.
    pub code_error: Option<MfaCodeFieldError>,
    /// Why the last command failed. A retry keeps it while it runs.
    pub failure: Option<MfaSettingsFailure>,
}

impl From<model::MfaSettingsState> for MfaSettingsState {
    fn from(state: model::MfaSettingsState) -> Self {
        Self {
            phase: state.phase.into(),
            activity: state.activity.into(),
            code_error: state.code_error.map(MfaCodeFieldError::from),
            failure: state.failure.map(MfaSettingsFailure::from),
        }
    }
}

/// Who is told the state of the MFA challenge screen. A call returns at once and never calls the
/// accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait MfaChallengeStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: MfaChallengeState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct ChallengeSink(Arc<dyn MfaChallengeStateListener>);

impl Listener for ChallengeSink {
    type Value = MfaChallengeState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingChallenge {
    state: watch::Receiver<model::ChallengeState>,
}

impl Watched for WatchingChallenge {
    type Value = MfaChallengeState;

    fn current(&self) -> MfaChallengeState {
        MfaChallengeState::from(*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<MfaChallengeState> {
        self.state.changed().await.ok()?;
        Some(MfaChallengeState::from(*self.state.borrow_and_update()))
    }
}

/// Who is told the state of the MFA settings page. A call returns at once and never calls the
/// accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait MfaSettingsStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: MfaSettingsState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct SettingsSink(Arc<dyn MfaSettingsStateListener>);

impl Listener for SettingsSink {
    type Value = MfaSettingsState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingSettings {
    state: watch::Receiver<model::MfaSettingsState>,
}

impl Watched for WatchingSettings {
    type Value = MfaSettingsState;

    fn current(&self) -> MfaSettingsState {
        MfaSettingsState::from(*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<MfaSettingsState> {
        self.state.changed().await.ok()?;
        Some(MfaSettingsState::from(*self.state.borrow_and_update()))
    }
}

#[cfg(test)]
#[path = "authentication_tests.rs"]
mod screen_tests;
