//! The turn of a change of the lock values that depends on something checked right before it.

use std::sync::MutexGuard;

use super::Settings;
use crate::domain::{DeviceCredential, LockMode, LockValues, PreferencesError, ProtectedKey};

/// Nobody else reads or writes the protected values while this is held, so what its owner checked
/// after taking it still holds at the write, however long the wait for the turn was.
///
/// Only its own methods may be called meanwhile: `refresh_lock` and the lock commands of
/// [`Settings`] take the same turn and would wait for ever. [`Settings::lock`] reads memory and
/// is free.
#[derive(Debug)]
pub struct LockTurn<'settings> {
    settings: &'settings Settings,
    _held: MutexGuard<'settings, ()>,
}

impl Settings {
    /// Waits for the turn. It can wait for the keystore: not for the main thread.
    pub fn lock_turn(&self) -> LockTurn<'_> {
        LockTurn {
            _held: self.take_protected_turn(),
            settings: self,
        }
    }
}

impl LockTurn<'_> {
    /// [`Settings::set_lock_mode`] in this turn.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_mode(&self, mode: LockMode) -> Result<(), PreferencesError> {
        self.settings
            .write_in_turn(ProtectedKey::LockMode, mode.as_wire())
    }

    /// [`Settings::set_grace_seconds`] in this turn.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_grace_seconds(&self, seconds: u32) -> Result<(), PreferencesError> {
        let text = seconds.to_string();
        self.settings
            .write_in_turn(ProtectedKey::GraceSeconds, &text)
    }

    /// [`Settings::set_device_credential`] in this turn.
    ///
    /// # Errors
    /// [`PreferencesError`] when the protected store failed; the previous value stays.
    pub fn set_device_credential(
        &self,
        credential: DeviceCredential,
    ) -> Result<(), PreferencesError> {
        self.settings
            .write_in_turn(ProtectedKey::DeviceCredential, credential.as_wire())
    }

    /// [`Settings::recover`] in this turn.
    ///
    /// # Errors
    /// [`PreferencesError`] when the store failed; the call can be repeated with the same values.
    pub fn recover(&self, values: LockValues) -> Result<(), PreferencesError> {
        self.settings.recover_in_turn(values)
    }
}
