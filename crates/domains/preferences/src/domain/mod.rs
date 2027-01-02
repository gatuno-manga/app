//! Domain layer of the preferences crate: the typed values, the protected-read results, the
//! errors and the two ports. It imports only `gatuno-core`, `std` and `thiserror`.

// First, and with `macro_use`: `reader` declares its enums with the `wire_enum!` of `values`.
#[macro_use]
mod values;

mod error;
mod ports;
mod protected;
mod reader;

pub use crate::domain::error::PreferencesError;
pub use crate::domain::ports::{
    MarkError, ProtectedFailure, ProtectedKey, ProtectedValues, Replacing, SettingsText,
    SettingsTextError,
};
pub use crate::domain::protected::{
    DEFAULT_GRACE_SECONDS, LockChoices, LockSnapshot, LockState, LockValues, ProtectedRead,
    Unreadable,
};
pub use crate::domain::reader::{
    DyslexiaPreset, FontFamily, FontSize, Italics, LetterSpacing, LineChars, LineHeight, LineWidth,
    ReaderNumber, ReaderStyle, ReaderTheme, ReaderValues, ReadingRuler, StepDirection, StepLimit,
    TextAlignment, WordSpacing,
};
pub use crate::domain::values::{
    BookType, DeviceCredential, DownloadNetwork, DownloadRules, FileState, LockMode,
    SensitiveContent, Theme,
};
