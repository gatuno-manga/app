//! `UniFFI` bindings of the `lock_state` module of the app crate (#429): the lock status, the
//! lock switch, the unlock request and the reset command, with their typed errors.
//!
//! The commands are exports of the `app` object and call the crate's machine; this file holds no
//! logic. No variant or field is named like a Kotlin standard type (`List`, `Map`, `Set`,
//! `Result`, `Error`): the generated code would shadow it.

use std::sync::Arc;

use gatuno_app::lock_state::{self, LockCommands, LockEnabled, LockStatus, UnlockAccepts};
use gatuno_core::ErrorCode;

use crate::app::App;
use crate::stream::{Listener, ListenerFailure, Subscription};

/// Whether the app is locked.
#[uniffi::remote(Enum)]
pub enum LockStatus {
    /// The app is open.
    Unlocked,
    /// The app is covered until an unlock request succeeds.
    Locked,
    /// The app is covered and the device cannot show the prompt: the cover offers Reset.
    LockedCannotPrompt,
}

/// The lock switch; a value that cannot be read counts as on.
#[uniffi::remote(Enum)]
pub enum LockEnabled {
    /// The lock is on, or its switch cannot be read.
    Enabled,
    /// The lock is off.
    Disabled,
}

/// What an unlock request takes as a proof; the cover words its description from it (`LOCK-C6`).
#[uniffi::remote(Enum)]
pub enum UnlockAccepts {
    /// A biometric or the screen lock of the device.
    DeviceCredential,
    /// A biometric alone.
    BiometricOnly,
}

/// Why an unlock request did not unlock. Kotlin shows one string per case and never the case
/// itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum UnlockError {
    /// The person dismissed the prompt.
    #[error("cancelled")]
    Cancelled,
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
    /// The authentication failed.
    #[error("failed")]
    Failed,
    /// No Activity is resumed.
    #[error("no UI")]
    NoUi,
    /// A prompt that accepts the screen lock is showing and this request needs a biometric. The
    /// cover shows nothing for it: the open prompt answers.
    #[error("another prompt is showing")]
    Busy,
    /// The prompt passed and the lost lock values could not be written again.
    #[error("the lock values could not be rewritten")]
    ValuesNotRewritten,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for UnlockError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<lock_state::UnlockError> for UnlockError {
    fn from(error: lock_state::UnlockError) -> Self {
        use lock_state::UnlockError as Source;
        match error {
            Source::Cancelled => Self::Cancelled,
            Source::LockedOut => Self::LockedOut,
            Source::NoScreenLock => Self::NoScreenLock,
            Source::NoBiometricsEnrolled => Self::NoBiometricsEnrolled,
            Source::NoSensor => Self::NoSensor,
            Source::Unavailable => Self::Unavailable,
            Source::Failed => Self::Failed,
            Source::NoUi => Self::NoUi,
            Source::Busy => Self::Busy,
            Source::ValuesNotRewritten => Self::ValuesNotRewritten,
        }
    }
}

/// Why a reset failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ResetError {
    /// The app is not locked with a prompt that cannot run.
    #[error("not locked with a prompt that cannot run")]
    NotCannotPrompt,
    /// The sign-out may have left tokens behind; the app stays locked.
    #[error("the sign-out may not have cleared the session")]
    SessionMayRemain,
    /// The person is signed out and the lock was not turned off; the app stays locked.
    #[error("the lock values could not be written")]
    ValuesNotWritten,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for ResetError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<lock_state::ResetError> for ResetError {
    fn from(error: lock_state::ResetError) -> Self {
        use lock_state::ResetError as Source;
        match error {
            Source::NotCannotPrompt => Self::NotCannotPrompt,
            Source::SessionMayRemain => Self::SessionMayRemain,
            Source::ValuesNotWritten => Self::ValuesNotWritten,
        }
    }
}

#[uniffi::export]
impl App {
    /// Asks for the prompt. Concurrent requests share the one prompt of the gate. It finishes
    /// whatever happens to its caller.
    ///
    /// # Errors
    ///
    /// The outcome of the prompt when it did not unlock, or the code of the gate.
    pub async fn unlock(&self) -> Result<(), UnlockError> {
        let commands = self.lock().commands();
        let gate = self.gate().clone();
        gate.run(unlock_run(commands)).await
    }

    /// What an unlock request takes now. It reads memory only.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn unlock_accepts(&self) -> Result<UnlockAccepts, ErrorCode> {
        let gate = self.gate();
        gate.enter()?;
        Ok(self.lock().accepts())
    }

    /// Signs out and writes the lock as off; only for the state "locked, cannot prompt". It
    /// finishes whatever happens to its caller.
    ///
    /// # Errors
    ///
    /// The typed failure, or the code of the gate.
    pub async fn reset_lock(&self) -> Result<(), ResetError> {
        let commands = self.lock().commands();
        let gate = self.gate().clone();
        gate.run(reset_run(commands)).await
    }

    /// Tells `listener` the lock status now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_lock_status(
        &self,
        listener: Arc<dyn LockStatusListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.lock().status();
        let gate = self.gate();
        gate.subscribe(watched, LockStatusSink(listener))
    }

    /// Tells `listener` the lock switch now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_lock_enabled(
        &self,
        listener: Arc<dyn LockEnabledListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.lock().enabled();
        let gate = self.gate();
        gate.subscribe(watched, LockEnabledSink(listener))
    }
}

async fn unlock_run(commands: LockCommands) -> Result<(), UnlockError> {
    commands.unlock().await.map_err(UnlockError::from)
}

async fn reset_run(commands: LockCommands) -> Result<(), ResetError> {
    commands.reset().await.map_err(ResetError::from)
}

/// Who is told the lock status. A call returns at once and never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait LockStatusListener: Send + Sync + std::fmt::Debug {
    /// The status: the current one first, then each change.
    fn value(&self, status: LockStatus) -> Result<(), ListenerFailure>;
    /// The status is gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// Who is told the lock switch. A call returns at once and never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait LockEnabledListener: Send + Sync + std::fmt::Debug {
    /// The switch: the current one first, then each change.
    fn value(&self, enabled: LockEnabled) -> Result<(), ListenerFailure>;
    /// The switch is gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct LockStatusSink(Arc<dyn LockStatusListener>);

impl Listener for LockStatusSink {
    type Value = LockStatus;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The bridge's listener over the interface Kotlin implements.
struct LockEnabledSink(Arc<dyn LockEnabledListener>);

impl Listener for LockEnabledSink {
    type Value = LockEnabled;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}
