//! The values the shell supplies, and the watch handle every value is read through.

use std::time::Duration;

use tokio::sync::watch;

/// Time since boot (elapsed realtime) the shell read when something happened. It does not
/// depend on the wall clock, so "time away" survives a clock change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElapsedRealtime(Duration);

impl ElapsedRealtime {
    /// Wraps a duration since boot.
    #[must_use]
    pub const fn new(since_boot: Duration) -> Self {
        Self(since_boot)
    }

    /// Wraps whole milliseconds since boot, the unit that crosses the FFI.
    #[must_use]
    pub const fn from_millis(millis: u64) -> Self {
        Self(Duration::from_millis(millis))
    }

    /// The time since boot.
    #[must_use]
    pub const fn since_boot(self) -> Duration {
        self.0
    }

    /// Whole milliseconds since boot, saturating at `u64::MAX`.
    #[must_use]
    pub fn as_millis(self) -> u64 {
        u64::try_from(self.0.as_millis()).unwrap_or(u64::MAX)
    }
}

/// Whether the app is in the foreground.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    /// An Activity is resumed.
    Foreground,
    /// No Activity is resumed.
    Background,
}

/// The app lifecycle and when it last changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lifecycle {
    /// Foreground or background.
    pub state: AppState,
    /// The elapsed realtime the shell read when the change happened.
    pub elapsed: ElapsedRealtime,
}

/// The kind of the current network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkKind {
    /// No network.
    None,
    /// A metered network.
    Metered,
    /// An unmetered network.
    Unmetered,
}

/// The network. `change` counts every change the shell reported, so a move from one Wi-Fi
/// network to another is a new value although the kind is the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    /// The kind of the network.
    pub kind: NetworkKind,
    /// How many changes were reported since the start; set by this crate, never by the shell.
    pub change: u64,
}

impl Network {
    /// The value after the shell reports `kind`: one more change, whatever the kind.
    #[must_use]
    pub const fn next(self, kind: NetworkKind) -> Self {
        Self {
            kind,
            change: self.change.wrapping_add(1),
        }
    }
}

/// What the device can authenticate with, as the shell reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanAuthenticate {
    /// Neither a screen lock nor biometrics.
    Nothing,
    /// A device credential only.
    DeviceCredentialOnly,
    /// A biometric is enrolled.
    BiometricEnrolled,
}

/// Whether the device credential may stand in for a biometric in a prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialFallback {
    /// The screen lock is accepted.
    Allowed,
    /// Only a biometric is accepted.
    Denied,
}

/// Whether the prompt gate has a prompt open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptShowing {
    /// No prompt is open.
    NotShowing,
    /// The gate called the port and the outcome has not returned.
    Showing,
}

/// The values the shell supplies at start, through the config record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartValues {
    /// Background when no Activity is resumed.
    pub lifecycle: Lifecycle,
    /// The network at start.
    pub network: NetworkKind,
    /// What the device can authenticate with at start.
    pub can_authenticate: CanAuthenticate,
}

/// A watchable value: the current one at any time, and the next one when it changes. A late
/// subscriber sees the current value.
#[derive(Debug, Clone)]
pub struct Watch<T> {
    receiver: watch::Receiver<T>,
}

impl<T: Clone + Send + Sync> Watch<T> {
    pub(crate) const fn new(receiver: watch::Receiver<T>) -> Self {
        Self { receiver }
    }

    /// The current value.
    #[must_use]
    pub fn current(&self) -> T {
        self.receiver.borrow().clone()
    }

    /// Waits for the next change and returns the value then. It returns every set, also one
    /// that repeats the value. `None` when the device object is gone.
    pub async fn changed(&mut self) -> Option<T> {
        self.receiver.changed().await.ok()?;
        Some(self.receiver.borrow_and_update().clone())
    }
}
