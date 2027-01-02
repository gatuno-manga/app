//! The preferences domain crate: the kept settings file and typed watchable values.
//!
//! The file holds the settings a second crate reads (theme, sensitive content, download rules)
//! and the reader values; the lock values are protected and live in the secret store. Both are
//! kept on a server change and on sign-out. [`Settings`], opened with [`open`], is the tier
//! object `gatuno-ffi` builds; `crates/ffi/src/preferences.rs` exports what crosses to Kotlin.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{SecretProtected, SettingsFile};
pub use application::{LockTurn, Setting, Settings, Watch};
pub use domain::{
    BookType, DEFAULT_GRACE_SECONDS, DeviceCredential, DownloadNetwork, DownloadRules,
    DyslexiaPreset, FileState, FontFamily, FontSize, Italics, LetterSpacing, LineChars, LineHeight,
    LineWidth, LockChoices, LockMode, LockSnapshot, LockState, LockValues, PreferencesError,
    ProtectedRead, ReaderNumber, ReaderStyle, ReaderTheme, ReaderValues, ReadingRuler,
    SensitiveContent, StepDirection, StepLimit, TextAlignment, Theme, Unreadable, WordSpacing,
};

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_session::SecretStore;

/// Opens the settings over the file at `path` and the secret store.
#[must_use]
pub fn open(path: PathBuf, secrets: Arc<dyn SecretStore>) -> Settings {
    let file = SettingsFile::new(path);
    let protected = SecretProtected::new(secrets, file.lock_rewrite_path());
    Settings::new(Arc::new(file), Arc::new(protected))
}
