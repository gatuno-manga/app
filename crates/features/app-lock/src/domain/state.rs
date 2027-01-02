//! What the page shows.

use gatuno_preferences::{DeviceCredential, LockChoices, LockMode, LockSnapshot, LockState};

use crate::domain::change::credential_in_force;

/// The grace period of a lock whose stored one cannot be read, as the lock state machine takes it.
const GRACE_WHEN_UNREADABLE: Grace = Grace::OneMinute;

/// The grace periods a person can choose (`LOCK-C3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grace {
    /// The app locks as soon as it is left.
    Immediately,
    /// 30 seconds.
    ThirtySeconds,
    /// One minute, the default.
    OneMinute,
    /// Five minutes.
    FiveMinutes,
    /// 15 minutes.
    FifteenMinutes,
}

impl Grace {
    /// Every choice, in the order of the list.
    pub const ALL: [Self; 5] = [
        Self::Immediately,
        Self::ThirtySeconds,
        Self::OneMinute,
        Self::FiveMinutes,
        Self::FifteenMinutes,
    ];

    /// The stored value, in whole seconds.
    #[must_use]
    pub const fn seconds(self) -> u32 {
        match self {
            Self::Immediately => 0,
            Self::ThirtySeconds => 30,
            Self::OneMinute => 60,
            Self::FiveMinutes => 300,
            Self::FifteenMinutes => 900,
        }
    }

    /// The choice stored as `seconds`; `None` when it is none of the list.
    #[must_use]
    pub fn from_seconds(seconds: u32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|grace| grace.seconds() == seconds)
    }
}

/// Whether the device can authenticate its user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScreenLock {
    /// It has a screen lock or a biometric.
    Present,
    /// It has neither.
    Absent,
}

/// Whether a prompt of the app shows, whoever asked for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromptOpen {
    /// One shows, and the page ignores every change.
    Showing,
    /// None shows.
    NotShowing,
}

/// The state of the page. It is whole at the first read: everything in it is in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// The switch. One that cannot be read is on: the app stays locked then (`LOCK-C9`).
    pub lock: LockMode,
    /// What unlocks the app now.
    pub credential: DeviceCredential,
    /// The grace period; `None` when the stored one is none of the list.
    pub grace: Option<Grace>,
    /// Whether the device can authenticate.
    pub screen_lock: ScreenLock,
    /// Whether a prompt shows.
    pub prompt: PromptOpen,
    /// Whether the page says that a choice went back to its default.
    pub choices: LockChoices,
}

impl State {
    /// The state from what is true now.
    #[must_use]
    pub fn of(values: &LockSnapshot, screen_lock: ScreenLock, prompt: PromptOpen) -> Self {
        let seconds = values.grace_seconds.readable();
        Self {
            lock: match values.state() {
                LockState::Disabled => LockMode::Disabled,
                LockState::Enabled | LockState::StillLocked(_) => LockMode::Enabled,
            },
            credential: credential_in_force(values),
            grace: seconds.map_or(Some(GRACE_WHEN_UNREADABLE), Grace::from_seconds),
            screen_lock,
            prompt,
            choices: LockChoices::Kept,
        }
    }

    /// The same state, saying of the choices what `choices` says.
    #[must_use]
    pub const fn telling(self, choices: LockChoices) -> Self {
        Self { choices, ..self }
    }
}
