//! What the page changes, and what a change must prove first.

use gatuno_preferences::{DeviceCredential, LockMode, LockSnapshot, LockState, ProtectedRead};

use crate::domain::Grace;

/// One change of the lock values. Each writes one value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The lock switch (`LOCK-C1`).
    Lock(LockMode),
    /// Whether the screen lock may stand in for a biometric (`LOCK-C5`).
    Credential(DeviceCredential),
    /// The grace period (`LOCK-C3`).
    Grace(Grace),
}

/// Whether a change asks the user to prove who they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    /// A prompt of its own must pass first.
    Needed,
    /// It is written with no prompt.
    NotNeeded,
}

impl Change {
    /// The rule of each change over the values `now`. What makes the lock weaker needs a proof, as
    /// turning it off does: the fallback on, a longer grace period, and any grace period when the
    /// stored one cannot be read, since nobody can say which is longer.
    #[must_use]
    pub fn proof(self, now: &LockSnapshot) -> Proof {
        let stored = now.grace_seconds.readable();
        let longer = |grace: Grace| stored.is_none_or(|stored| grace.seconds() > stored);
        match self {
            Self::Grace(grace) if !longer(grace) => Proof::NotNeeded,
            Self::Lock(_) | Self::Credential(_) | Self::Grace(_) => Proof::Needed,
        }
    }

    /// Whether there is anything to change: a lock that is off has no grace period to choose.
    #[must_use]
    pub fn applies(self, now: &LockSnapshot) -> bool {
        !matches!(self, Self::Grace(_)) || now.state() != LockState::Disabled
    }

    /// What the prompt of the change accepts. The switch and the grace period ask for what unlocks
    /// the app, so a lock that turns on is one the user can open. Turning the fallback off asks
    /// for a biometric alone, since nothing else unlocks afterwards. Turning it on takes the
    /// screen lock too: it is the way out of a biometric that is gone, broken or locked out.
    #[must_use]
    pub const fn accepts(self, now: &LockSnapshot) -> DeviceCredential {
        match self {
            Self::Credential(credential) => credential,
            Self::Lock(_) | Self::Grace(_) => credential_in_force(now),
        }
    }

    /// Whether the stored values already are what the change asks for. A value that cannot be
    /// read is never the wanted one.
    #[must_use]
    pub fn holds(self, now: &LockSnapshot) -> bool {
        match self {
            Self::Lock(mode) => now.mode.readable() == Some(mode),
            Self::Credential(credential) => now.credential.readable() == Some(credential),
            Self::Grace(grace) => now.grace_seconds.readable() == Some(grace.seconds()),
        }
    }
}

/// What the lock accepts now, as the lock state machine of the app crate reads it: a value
/// unreadable for now is the stricter one, and one whose key is gone is the default.
#[must_use]
pub const fn credential_in_force(now: &LockSnapshot) -> DeviceCredential {
    match now.credential {
        ProtectedRead::Value(credential) | ProtectedRead::Missing(credential) => credential,
        ProtectedRead::UnreadableForNow => DeviceCredential::Denied,
        ProtectedRead::KeyGone => DeviceCredential::Allowed,
    }
}

/// Why a change was not made. The stored value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ChangeError {
    /// It was asked for while a prompt or another change was open, with the app not in front, on
    /// a closed page, or for a grace period of a lock that is off: there is nothing to say
    /// (`LOCK-C15`).
    #[error("ignored")]
    Ignored,
    /// The person dismissed the prompt: there is nothing to say (`LOCK-C1`).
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
    /// The authentication failed.
    #[error("failed")]
    Failed,
    /// The page, the user or the app in front was not the same one any more when the prompt
    /// passed, or none could show, so there is no proof of this change.
    #[error("interrupted")]
    Interrupted,
    /// The value could not be stored (`LOCK-C12`).
    #[error("not saved")]
    NotSaved,
    /// The core stopped meanwhile.
    #[error("stopped")]
    Stopped,
}
