//! The preferences domain crate: the kept settings file and typed watchable values.
//!
//! The file holds the settings a second crate reads (theme, sensitive content, download rules);
//! the lock values are protected and live in the secret store. Both are kept on a server change
//! and on sign-out. Nothing here is exported over `UniFFI`; `Preferences` below is the tier object
//! `gatuno-ffi` still builds, and #483 wires [`Settings`] into it.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{SecretProtected, SettingsFile};
pub use application::{Setting, Settings};
pub use domain::{
    BookType, DeviceCredential, DownloadNetwork, DownloadRules, LockMode, LockSnapshot, LockState,
    LockValues, PreferencesError, ProtectedRead, SensitiveContent, Theme, Unreadable,
};

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_session::SecretStore;

/// Opens the settings over the file at `path` and the secret store.
#[must_use]
pub fn open(path: PathBuf, secrets: Arc<dyn SecretStore>) -> Settings {
    Settings::new(
        Arc::new(SettingsFile::new(path)),
        Arc::new(SecretProtected::new(secrets)),
    )
}

/// The preferences domain object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Preferences {}

impl Preferences {
    /// Builds the object. It takes no input until #483 gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Preferences::build()), "Preferences");
    }
}
