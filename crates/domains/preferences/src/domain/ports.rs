//! The two ports the crate reads and writes through. `adapters` implements them over the file
//! system and the secret-store port; tests may use their own.

use std::fmt;

/// A failure to read or write the settings text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsTextError;

/// The settings file as text. A missing file reads as `Ok(None)`.
pub trait SettingsText: Send + Sync + fmt::Debug {
    /// The whole text, or `None` when there is no file.
    ///
    /// # Errors
    /// [`SettingsTextError`] when the file exists but cannot be read.
    fn read(&self) -> Result<Option<String>, SettingsTextError>;

    /// Replaces the whole text. All or nothing: after a failure, a read returns the old text.
    ///
    /// # Errors
    /// [`SettingsTextError`] when the text was not stored.
    fn write(&self, text: &str) -> Result<(), SettingsTextError>;

    /// Keeps `text`, the content of a file that is not valid settings, beside the file as
    /// `<name>.corrupt`, replacing the copy a former call made.
    ///
    /// # Errors
    /// [`SettingsTextError`] when the copy was not stored.
    fn set_aside(&self, text: &str) -> Result<(), SettingsTextError>;
}

/// The three protected entries, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtectedKey {
    /// The lock switch.
    LockMode,
    /// The grace period in whole seconds.
    GraceSeconds,
    /// Whether the device credential is allowed.
    DeviceCredential,
}

/// Why the protected store could not answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectedFailure {
    /// A failure that may pass.
    Transient,
    /// The key is gone for good.
    KeyGone,
}

/// The protected entries as text.
pub trait ProtectedValues: Send + Sync + fmt::Debug {
    /// The text of the entry, or `None` when there is none. A value that is not valid text is an
    /// error of kind `KeyGone`: it cannot be trusted and recover rewrites it.
    ///
    /// # Errors
    /// [`ProtectedFailure`] when the store could not answer.
    fn read(&self, key: ProtectedKey) -> Result<Option<String>, ProtectedFailure>;

    /// Stores the text of one entry.
    ///
    /// # Errors
    /// [`ProtectedFailure`] when it was not stored.
    fn write(&self, key: ProtectedKey, text: &str) -> Result<(), ProtectedFailure>;

    /// Deletes every protected entry and the key, so a later write works under a new key.
    ///
    /// # Errors
    /// [`ProtectedFailure`] when entries may remain; the call can be repeated.
    fn clear(&self) -> Result<(), ProtectedFailure>;
}
