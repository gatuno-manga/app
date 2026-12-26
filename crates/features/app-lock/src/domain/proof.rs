//! What asking the user to prove who they are gives back.

/// How a proof ended. Only [`ProofOutcome::Success`] is a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use = "only `Success` proves the user"]
pub enum ProofOutcome {
    /// The person authenticated.
    Success,
    /// The person dismissed the prompt.
    Cancelled,
    /// Too many failed attempts; the sensor is locked.
    LockedOut,
    /// The device has no screen lock.
    NoScreenLock,
    /// No biometric is enrolled.
    NoBiometricsEnrolled,
    /// The device has no sensor.
    NoSensor,
    /// The authenticators cannot be used now.
    Unavailable,
    /// The authentication failed for another reason.
    Failed,
    /// No Activity is resumed, so no prompt can show.
    NoUi,
    /// Another prompt is showing, and it accepts the screen lock while this proof needs a
    /// biometric. Nothing was asked: the change is ignored, with no message (`LOCK-C15`).
    Busy,
}
