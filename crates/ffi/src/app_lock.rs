//! `UniFFI` bindings of the `gatuno-app-lock` crate: the app lock settings page (#595).
//!
//! [`AppLock::open_page`] builds an [`AppLockPage`], which takes no input. Its state has a
//! stream, is whole at the first read and never waits for the server (`LOCK-O1`): there is no
//! loading and no failed state. The lock status and the unlock command of the cover are not here
//! but in `app_lock_state.rs`.
//!
//! Every `set_...` command is a suspend function that answers when the change ended. The state
//! changes when the value is stored and not before, so a change that throws
//! [`AppLockChangeError`] leaves the control where it was. The rules (which prompt, whose proof)
//! are the crate's: Kotlin asks for a change and maps the error to a text, or to none for
//! `Ignored` and `Dismissed`.

use std::future::Future;
use std::sync::Arc;

use gatuno_app_lock::Page;
use gatuno_app_lock::domain::{
    self as model, Change, ChangeError, DeviceCredential, Grace as AppLockGrace, LockChoices,
    LockMode, PromptOpen, ScreenLock as DeviceScreenLock,
};
use gatuno_core::ErrorCode;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `app-lock` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct AppLock {
    inner: gatuno_app_lock::AppLock,
    gate: Gate,
}

impl Feature for AppLock {
    /// Over the lock values, the device, whose gate opens every prompt, and the session.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_app_lock::Wiring {
            preferences: over.domains.preferences.shared_settings(),
            device: over.capabilities.device.inner(),
            session: over.capabilities.session.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_app_lock::AppLock::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl AppLock {
    /// The app lock settings page. It takes no input and returns at once with the whole state;
    /// the caller closes it when the page leaves the back stack. A guest can open it (`LOCK-R2`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_page(&self) -> Result<Arc<AppLockPage>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(AppLockPage {
            page: self.inner.open_page(),
            gate: self.gate.clone(),
        }))
    }

    /// Tells `listener` whether the notice after an unlock has to say that a choice of the lock
    /// went back to its default, now and then each change, until the subscription is cancelled.
    /// [`AppLock::answer_choices`] and the page ([`AppLockPage::told_choices`]) end it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_choices(
        &self,
        listener: Arc<dyn LockChoicesListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.inner.choices();
        self.gate.subscribe(watched, ChoicesSink(listener))
    }

    /// The person answered the notice. It touches memory only.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn answer_choices(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.inner.answer_choices();
        Ok(())
    }
}

/// The object of the page. Closing it ends its watches, and a prompt still open then changes
/// nothing.
#[derive(Debug, uniffi::Object)]
pub struct AppLockPage {
    page: Page,
    gate: Gate,
}

/// What a change answers.
type Answer = Result<(), AppLockChangeError>;

impl AppLockPage {
    /// Asks for `change` before the first await of its caller, so of two quick taps the second
    /// finds the first. A refusing gate asks for nothing.
    fn ask(&self, change: Change) -> impl Future<Output = Answer> + Send + 'static {
        ended(self.gate.enter().map(|()| self.page.change(change)))
    }
}

async fn ended(
    asked: Result<impl Future<Output = Result<(), ChangeError>> + Send, ErrorCode>,
) -> Answer {
    Ok(asked?.await?)
}

#[uniffi::export]
impl AppLockPage {
    /// The state now, so the page has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<AppLockPageState, ErrorCode> {
        self.gate.enter()?;
        Ok(self.page.state().into())
    }

    /// Tells `listener` the state now and then each change, until the subscription is cancelled
    /// (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn AppLockPageStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingPage(self.page.watch());
        self.gate.subscribe(watched, PageSink(listener))
    }

    /// Turns the lock on or off (`LOCK-C1`), after a prompt that accepts what unlocks the app.
    ///
    /// # Errors
    ///
    /// [`AppLockChangeError`]; the switch stays.
    pub async fn set_lock(&self, mode: LockMode) -> Result<(), AppLockChangeError> {
        let asked = self.ask(Change::Lock(mode));
        self.gate.run(asked).await
    }

    /// Says whether the screen lock may stand in for a biometric (`LOCK-C5`). Turning it off
    /// asks for a biometric first, and turning it on for a biometric or the screen lock.
    ///
    /// # Errors
    ///
    /// [`AppLockChangeError`]; the switch stays.
    pub async fn set_device_credential(
        &self,
        credential: DeviceCredential,
    ) -> Result<(), AppLockChangeError> {
        let asked = self.ask(Change::Credential(credential));
        self.gate.run(asked).await
    }

    /// Stores the grace period (`LOCK-C3`). A longer one than the stored one asks for a proof first.
    ///
    /// # Errors
    ///
    /// [`AppLockChangeError`]; the previous choice stays.
    pub async fn set_grace(&self, grace: AppLockGrace) -> Result<(), AppLockChangeError> {
        let asked = self.ask(Change::Grace(grace));
        self.gate.run(asked).await
    }

    /// The page showed that a choice went back to its default: no later page says it again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn told_choices(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.page.told_choices();
        Ok(())
    }

    /// The page shows no more, though it stays in the back stack: a prompt it asked for no
    /// longer changes anything.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn leave(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.page.leave();
        Ok(())
    }
}

/// The lock switch.
#[uniffi::remote(Enum)]
pub enum LockMode {
    Disabled,
    Enabled,
}

/// Whether the screen lock may stand in for a biometric.
#[uniffi::remote(Enum)]
pub enum DeviceCredential {
    Allowed,
    Denied,
}

/// Whether the choices of the lock are to be told as back at their defaults.
#[uniffi::remote(Enum)]
pub enum LockChoices {
    Kept,
    Replaced,
}

/// The grace periods of the list, `Grace` in the crate.
#[uniffi::remote(Enum)]
pub enum AppLockGrace {
    Immediately,
    ThirtySeconds,
    OneMinute,
    FiveMinutes,
    FifteenMinutes,
}

/// Whether the device can authenticate its user, `ScreenLock` in the crate.
#[uniffi::remote(Enum)]
pub enum DeviceScreenLock {
    Present,
    Absent,
}

/// Whether a prompt of the app shows.
#[uniffi::remote(Enum)]
pub enum PromptOpen {
    Showing,
    NotShowing,
}

/// The state of the page.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AppLockPageState {
    /// The lock switch. One that cannot be read is on: the app stays locked then.
    pub lock: LockMode,
    /// What unlocks the app now.
    pub credential: DeviceCredential,
    /// The grace period; none when the stored one is not in the list.
    pub grace: Option<AppLockGrace>,
    /// Whether the device can authenticate (`LOCK-C10`).
    pub screen_lock: DeviceScreenLock,
    /// Whether a prompt shows; the commands are ignored then.
    pub prompt: PromptOpen,
    /// Whether the page says that a choice went back to its default.
    pub choices: LockChoices,
}

impl From<model::State> for AppLockPageState {
    fn from(state: model::State) -> Self {
        Self {
            lock: state.lock,
            credential: state.credential,
            grace: state.grace,
            screen_lock: state.screen_lock,
            prompt: state.prompt,
            choices: state.choices,
        }
    }
}

/// Why a change was not made. The stored value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum AppLockChangeError {
    /// It came while a prompt or another change was open: there is nothing to say.
    #[error("ignored")]
    Ignored,
    /// The person dismissed the prompt: there is nothing to say.
    #[error("dismissed")]
    Dismissed,
    /// Too many failed attempts.
    #[error("locked out")]
    LockedOut,
    /// The device has no screen lock.
    #[error("no screen lock")]
    NoScreenLock,
    /// No biometric is enrolled.
    #[error("no biometrics enrolled")]
    NoBiometricsEnrolled,
    /// The device has no sensor.
    #[error("no sensor")]
    NoSensor,
    /// The authenticators cannot be used now.
    #[error("unavailable")]
    Unavailable,
    /// The authentication failed, or its proof was not of this change any more.
    #[error("not proved")]
    NotProved,
    /// The value could not be stored (`LOCK-C12`).
    #[error("not saved")]
    NotSaved,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for AppLockChangeError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<ChangeError> for AppLockChangeError {
    fn from(error: ChangeError) -> Self {
        match error {
            ChangeError::Ignored => Self::Ignored,
            ChangeError::Dismissed => Self::Dismissed,
            ChangeError::LockedOut => Self::LockedOut,
            ChangeError::NoScreenLock => Self::NoScreenLock,
            ChangeError::NoBiometricsEnrolled => Self::NoBiometricsEnrolled,
            ChangeError::NoSensor => Self::NoSensor,
            ChangeError::Unavailable => Self::Unavailable,
            ChangeError::Failed | ChangeError::Interrupted => Self::NotProved,
            ChangeError::NotSaved => Self::NotSaved,
            ChangeError::Stopped => ErrorCode::Transient.into(),
        }
    }
}

/// Who is told whether a choice of the lock went back to its default. A call returns at once and
/// never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait LockChoicesListener: Send + Sync + std::fmt::Debug {
    /// The value: the current one first, then each change.
    fn value(&self, choices: LockChoices) -> Result<(), ListenerFailure>;
    /// The value is gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct ChoicesSink(Arc<dyn LockChoicesListener>);

impl Listener for ChoicesSink {
    type Value = LockChoices;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// Who is told the state of the page. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait AppLockPageStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: AppLockPageState) -> Result<(), ListenerFailure>;
    /// The page is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct PageSink(Arc<dyn AppLockPageStateListener>);

impl Listener for PageSink {
    type Value = AppLockPageState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingPage(watch::Receiver<model::State>);

impl Watched for WatchingPage {
    type Value = AppLockPageState;

    fn current(&self) -> AppLockPageState {
        (*self.0.borrow()).into()
    }

    async fn changed(&mut self) -> Option<AppLockPageState> {
        self.0.changed().await.ok()?;
        Some((*self.0.borrow_and_update()).into())
    }
}

#[cfg(test)]
#[path = "app_lock_tests.rs"]
mod page_tests;
