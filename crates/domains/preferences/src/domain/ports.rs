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

/// Whether a replacement of all the protected entries is under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Replacing {
    /// The entries are whole.
    Whole,
    /// A replacement began and did not end: an entry that is missing says nothing.
    Begun,
}

/// The mark of a replacement could not be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkError;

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

    /// Whether a replacement of all the entries was begun and not ended, by this process or by one
    /// before it. It is kept apart from the entries, so [`clear`](Self::clear) does not touch it,
    /// and an answer that cannot be had counts as begun.
    fn replacing(&self) -> Replacing;

    /// Keeps, for the next process too, that a replacement of all the entries begins.
    ///
    /// # Errors
    /// [`MarkError`] when it was not kept: then no entry may be touched.
    fn begin_replacing(&self) -> Result<(), MarkError>;

    /// The replacement is complete.
    ///
    /// # Errors
    /// [`MarkError`] when it still counts as begun; the replacement can be repeated.
    fn end_replacing(&self) -> Result<(), MarkError>;

    /// Whether a choice was replaced by its default and the person was not told yet, in this
    /// process or in one before it. Kept apart from the entries, as the mark of a replacement is;
    /// an answer that cannot be had counts as not told.
    fn replaced_untold(&self) -> bool;

    /// Keeps, for the next process too, that the person is to be told.
    ///
    /// # Errors
    /// [`MarkError`] when it was not kept: then no entry may be touched.
    fn keep_replaced(&self) -> Result<(), MarkError>;

    /// The person was told.
    ///
    /// # Errors
    /// [`MarkError`] when it still counts as not told.
    fn forget_replaced(&self) -> Result<(), MarkError>;
}
