//! The biometric prompt port and the gate that allows one prompt at a time.

use crate::values::CredentialFallback;

/// How a prompt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptOutcome {
    /// The person authenticated.
    Success,
    /// The person dismissed the prompt.
    Cancelled,
    /// Too many failed attempts; the sensor is locked.
    LockedOut,
    /// The device has no screen lock.
    NoScreenLock,
    /// No biometric is enrolled. Only when no prompt was shown.
    NoBiometricsEnrolled,
    /// The device has no sensor.
    NoSensor,
    /// The authenticators cannot be used now.
    Unavailable,
    /// The authentication failed for another reason.
    Failed,
    /// No Activity is resumed, so no prompt can show.
    NoUi,
    /// The gate's own answer, never the port's: a prompt that accepts the screen lock is showing,
    /// and this request accepts a biometric only. Nothing was asked of the user for it.
    Busy,
}

/// The port the shell implements; one call shows the prompt and returns how it ended.
///
/// An implementation keeps no Activity: it asks the shell's holder at call time and answers
/// [`PromptOutcome::NoUi`] when none is resumed.
#[async_trait::async_trait]
pub trait BiometricPrompt: Send + Sync + std::fmt::Debug {
    /// Shows the prompt. `fallback` lets the screen lock stand in for a
    /// biometric.
    async fn prompt(&self, fallback: CredentialFallback) -> PromptOutcome;
}
