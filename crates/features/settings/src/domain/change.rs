//! What the hub and its pages change, and why a change was not stored.

use gatuno_preferences::{
    DyslexiaPreset, FontFamily, Italics, PreferencesError, ReaderNumber, ReaderTheme, ReadingRuler,
    SensitiveContent, StepDirection, TextAlignment, Theme,
};

/// One change of one value of `preferences`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Change {
    /// The theme of the app (`SET-C1`).
    Theme(Theme),
    /// Whether sensitive content is shown (`SET-C3`).
    SensitiveContent(SensitiveContent),
    /// The reader theme (`SET-C4`), as the ones below.
    ReaderTheme(ReaderTheme),
    /// The font family of the reader.
    FontFamily(FontFamily),
    /// The paragraph alignment of the reader.
    TextAlignment(TextAlignment),
    /// Whether the reader draws italics.
    Italics(Italics),
    /// Whether the reading ruler is on.
    ReadingRuler(ReadingRuler),
    /// Whether the dyslexia preset is on.
    DyslexiaPreset(DyslexiaPreset),
    /// One step of a number of the reader.
    Step(ReaderNumber, StepDirection),
}

/// Why a change was not stored. The previous value stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
pub enum WriteError {
    /// The value could not be written.
    #[error("the setting was not written")]
    NotWritten,
    /// The settings file cannot be read, so it is not replaced. The next write tries again.
    #[error("the settings file is unreadable")]
    Unreadable,
    /// The core stopped before the write ended.
    #[error("the core stopped")]
    Stopped,
}

impl From<PreferencesError> for WriteError {
    fn from(error: PreferencesError) -> Self {
        match error {
            PreferencesError::FileUnreadable => Self::Unreadable,
            // The hub writes no protected value; the lock is of its own page.
            PreferencesError::FileWrite
            | PreferencesError::ProtectedTransient
            | PreferencesError::ProtectedKeyGone => Self::NotWritten,
        }
    }
}
