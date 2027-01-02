//! What a read of a protected value gives, and the lock state built from the three reads.

use crate::domain::values::{DeviceCredential, LockMode};

/// Why a protected value cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// The store failed in a way that may pass. Nothing was rewritten or deleted; the next read
    /// asks again.
    ForNow,
    /// The key is gone, or the stored bytes cannot be trusted. Only recover fixes it.
    KeyGone,
}

/// The four results of a read of a protected value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectedRead<T> {
    /// The stored value.
    Value(T),
    /// No stored value: the default.
    Missing(T),
    /// The store could not answer for now.
    UnreadableForNow,
    /// The key is gone.
    KeyGone,
}

impl<T: Copy> ProtectedRead<T> {
    /// The read of an entry whose replacement is not complete: with nothing stored its value was
    /// lost, and it is not at its default.
    const fn while_replacing(self) -> Self {
        match self {
            Self::Missing(_) => Self::KeyGone,
            Self::Value(_) | Self::UnreadableForNow | Self::KeyGone => self,
        }
    }

    /// The value when there is one or the default when it is missing; `None` when unreadable.
    #[must_use]
    pub const fn readable(self) -> Option<T> {
        match self {
            Self::Value(value) | Self::Missing(value) => Some(value),
            Self::UnreadableForNow | Self::KeyGone => None,
        }
    }

    /// Why it is unreadable, or `None` when it is not.
    #[must_use]
    pub const fn unreadable(self) -> Option<Unreadable> {
        match self {
            Self::UnreadableForNow => Some(Unreadable::ForNow),
            Self::KeyGone => Some(Unreadable::KeyGone),
            Self::Value(_) | Self::Missing(_) => None,
        }
    }
}

/// The lock as the app tier sees it. `StillLocked` is not `On`: it says the app stays locked
/// because the switch cannot be read, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    /// The lock is off.
    Disabled,
    /// The lock is on.
    Enabled,
    /// The switch is unreadable: the app stays locked.
    StillLocked(Unreadable),
}

/// The values a caller gives to recover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockValues {
    /// The lock switch.
    pub mode: LockMode,
    /// The grace period in whole seconds.
    pub grace_seconds: u32,
    /// Whether the device credential is allowed.
    pub credential: DeviceCredential,
}

/// The grace period when none is stored, in whole seconds.
pub const DEFAULT_GRACE_SECONDS: u32 = 60;

/// Whether the choices of the lock are the ones the person made, as far as they were told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockChoices {
    /// Nothing to tell.
    Kept,
    /// A choice was replaced by its default and the person was not told yet.
    Replaced,
}

/// Whether writing `new` over `old` puts the choice back to `default`.
fn replaced<T: Copy + PartialEq>(old: ProtectedRead<T>, new: T, default: T) -> bool {
    new == default && old.readable() != Some(new)
}

/// The three protected values, each read by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockSnapshot {
    /// The lock switch.
    pub mode: ProtectedRead<LockMode>,
    /// The grace period in whole seconds.
    pub grace_seconds: ProtectedRead<u32>,
    /// Whether the device credential is allowed.
    pub credential: ProtectedRead<DeviceCredential>,
}

impl LockMode {
    const fn state(self) -> LockState {
        match self {
            Self::Disabled => LockState::Disabled,
            Self::Enabled => LockState::Enabled,
        }
    }
}

impl LockSnapshot {
    /// The same reads while a replacement of the three values is not complete. The switch counts
    /// as lost whatever is stored: until the last value is there the app stays locked.
    #[must_use]
    pub const fn while_replacing(self) -> Self {
        Self {
            mode: ProtectedRead::KeyGone,
            grace_seconds: self.grace_seconds.while_replacing(),
            credential: self.credential.while_replacing(),
        }
    }

    /// Whether writing `new` over these reads puts a choice back to its default: the grace
    /// period or the fallback, unread or different before. The switch is not one: no default
    /// turns a lock off, and whoever is locked sees that it is on.
    #[must_use]
    pub fn replaces_a_choice(&self, new: &LockValues) -> bool {
        replaced(self.grace_seconds, new.grace_seconds, DEFAULT_GRACE_SECONDS)
            || replaced(self.credential, new.credential, DeviceCredential::default())
    }

    /// The lock state: the switch, or "still locked" when it cannot be read.
    #[must_use]
    pub const fn state(&self) -> LockState {
        match self.mode {
            ProtectedRead::Value(mode) | ProtectedRead::Missing(mode) => mode.state(),
            ProtectedRead::UnreadableForNow => LockState::StillLocked(Unreadable::ForNow),
            ProtectedRead::KeyGone => LockState::StillLocked(Unreadable::KeyGone),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::domain::protected::{LockSnapshot, LockState, ProtectedRead, Unreadable};
    use crate::domain::{DeviceCredential, LockMode};

    #[test]
    fn an_unreadable_switch_is_still_locked_and_not_on() {
        let snapshot = LockSnapshot {
            mode: ProtectedRead::KeyGone,
            grace_seconds: ProtectedRead::Missing(60),
            credential: ProtectedRead::Value(DeviceCredential::Allowed),
        };
        assert_eq!(
            snapshot.state(),
            LockState::StillLocked(Unreadable::KeyGone)
        );
        assert_ne!(snapshot.state(), LockState::Enabled);
        let missing = LockSnapshot {
            mode: ProtectedRead::Missing(LockMode::Disabled),
            ..snapshot
        };
        assert_eq!(missing.state(), LockState::Disabled);
    }
}
