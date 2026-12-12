//! The config record the shell hands to `Core` at start (#384).
//!
//! Paths only. The record carries no server URL, no pending-change marker and no stored device
//! id: the bootstrap file holds those, and only this crate reads and writes it (#402). The
//! secret-store port (#383) and the biometric prompt port (#544) add their own fields; the
//! crates below the app crate never see the record, `ffi` passes each `build()` what it needs.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_core::DeviceId;
use gatuno_device::{BiometricPrompt, StartValues};
use gatuno_session::SecretStore;
#[cfg(test)]
use gatuno_session::{Owner, Secret, SecretId, SecretStoreError};

/// Declares a newtype over a path, so a field cannot take another field's path.
macro_rules! path_newtype {
    ($($(#[$meta:meta])* $name:ident;)+) => {
        $(
            $(#[$meta])*
            #[derive(Debug, Clone, PartialEq, Eq, Hash)]
            pub struct $name(PathBuf);

            impl $name {
                /// Wraps the path as given; it is neither checked nor created.
                #[must_use]
                pub fn new(path: impl Into<PathBuf>) -> Self {
                    Self(path.into())
                }

                /// The path.
                #[must_use]
                pub fn as_path(&self) -> &Path {
                    &self.0
                }
            }
        )+
    };
}

path_newtype! {
    /// The directory of the bootstrap file. Kept on a server change.
    BootstrapDir;
    /// The path of the settings file. Kept on a server change.
    SettingsFile;
    /// The directory of every `SQLite` file. A wiped root.
    StoreDir;
    /// The directory of the cover store. A wiped root.
    CoverDir;
    /// The directory of the page cache. A wiped root.
    PageCacheDir;
    /// The directory of the downloads. A wiped root.
    DownloadDir;
    /// The directory of the log files. A wiped root.
    LogDir;
    /// The trash sibling of a wiped root: same parent, so the same filesystem.
    TrashDir;
}

/// What the shell hands to `Core` at start.
#[derive(Debug, Clone)]
pub struct Config {
    /// The directory of the bootstrap file.
    pub bootstrap_dir: BootstrapDir,
    /// The settings file path.
    pub settings_file: SettingsFile,
    /// The store directory.
    pub store_dir: StoreDir,
    /// The cover directory.
    pub cover_dir: CoverDir,
    /// The page-cache directory.
    pub page_cache_dir: PageCacheDir,
    /// The download directory.
    pub download_dir: DownloadDir,
    /// The log directory.
    pub log_dir: LogDir,
    /// The trash sibling of the store directory.
    pub store_trash: TrashDir,
    /// The trash sibling of the cover directory.
    pub cover_trash: TrashDir,
    /// The trash sibling of the page-cache directory.
    pub page_cache_trash: TrashDir,
    /// The trash sibling of the download directory.
    pub download_trash: TrashDir,
    /// The trash sibling of the log directory.
    pub log_trash: TrashDir,
    /// A device id the shell derived from the platform. Stored in the bootstrap file on the
    /// first start; from then on the stored one is used and this is ignored.
    pub device_id_candidate: DeviceId,
    /// The secret store the shell implements; `ffi` hands it to the crates that use it.
    pub secret_store: Arc<dyn SecretStore>,
    /// The biometric prompt the shell implements; `ffi` hands it to `gatuno-device`.
    pub biometric_prompt: Arc<dyn BiometricPrompt>,
    /// The lifecycle, network and "device can authenticate" values at start.
    pub device_start: StartValues,
}

#[cfg(test)]
#[derive(Debug)]
struct EmptyStore;

#[cfg(test)]
impl SecretStore for EmptyStore {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

#[cfg(test)]
#[derive(Debug)]
struct NoPrompt;

#[cfg(test)]
#[gatuno_device::async_trait]
impl BiometricPrompt for NoPrompt {
    async fn prompt(&self, _: gatuno_device::CredentialFallback) -> gatuno_device::PromptOutcome {
        gatuno_device::PromptOutcome::NoUi
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use gatuno_core::DeviceId;
    use gatuno_device::{
        AppState, CanAuthenticate, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
    };
    use tempfile::tempdir;

    use super::{
        BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
        TrashDir,
    };

    const CANDIDATE: &str = "123e4567-e89b-12d3-a456-426614174000";

    fn config_under(root: &Path) -> Config {
        Config {
            bootstrap_dir: BootstrapDir::new(root.join("boot")),
            settings_file: SettingsFile::new(root.join("settings/settings.json")),
            store_dir: StoreDir::new(root.join("store")),
            cover_dir: CoverDir::new(root.join("covers")),
            page_cache_dir: PageCacheDir::new(root.join("pages")),
            download_dir: DownloadDir::new(root.join("downloads")),
            log_dir: LogDir::new(root.join("logs")),
            store_trash: TrashDir::new(root.join("store.trash")),
            cover_trash: TrashDir::new(root.join("covers.trash")),
            page_cache_trash: TrashDir::new(root.join("pages.trash")),
            download_trash: TrashDir::new(root.join("downloads.trash")),
            log_trash: TrashDir::new(root.join("logs.trash")),
            device_id_candidate: DeviceId::new(CANDIDATE).unwrap(),
            secret_store: Arc::new(super::EmptyStore),
            biometric_prompt: Arc::new(super::NoPrompt),
            device_start: StartValues {
                lifecycle: Lifecycle {
                    state: AppState::Background,
                    elapsed: ElapsedRealtime::from_millis(0),
                },
                network: NetworkKind::None,
                can_authenticate: CanAuthenticate::Nothing,
            },
        }
    }

    #[test]
    fn a_record_built_from_temporary_paths_keeps_the_kept_paths() {
        let temporary = tempdir().unwrap();
        let root = temporary.path();
        let config = config_under(root);

        assert_eq!(config.bootstrap_dir.as_path(), root.join("boot"));
        assert_eq!(
            config.settings_file.as_path(),
            root.join("settings/settings.json")
        );
        assert_eq!(config.device_id_candidate.as_str(), CANDIDATE);
    }

    #[test]
    fn a_record_built_from_temporary_paths_keeps_the_wiped_roots_and_trashes() {
        let temporary = tempdir().unwrap();
        let root = temporary.path();
        let config = config_under(root);
        let expected = [
            (config.store_dir.as_path(), "store"),
            (config.cover_dir.as_path(), "covers"),
            (config.page_cache_dir.as_path(), "pages"),
            (config.download_dir.as_path(), "downloads"),
            (config.log_dir.as_path(), "logs"),
            (config.store_trash.as_path(), "store.trash"),
            (config.cover_trash.as_path(), "covers.trash"),
            (config.page_cache_trash.as_path(), "pages.trash"),
            (config.download_trash.as_path(), "downloads.trash"),
            (config.log_trash.as_path(), "logs.trash"),
        ];
        let wrong = expected
            .iter()
            .filter(|(path, name)| *path != root.join(name))
            .count();
        assert_eq!(wrong, 0);
    }

    #[test]
    fn each_trash_is_a_sibling_of_its_wiped_root() {
        let temporary = tempdir().unwrap();
        let config = config_under(temporary.path());
        let pairs = [
            (config.store_dir.as_path(), config.store_trash.as_path()),
            (config.cover_dir.as_path(), config.cover_trash.as_path()),
            (
                config.page_cache_dir.as_path(),
                config.page_cache_trash.as_path(),
            ),
            (
                config.download_dir.as_path(),
                config.download_trash.as_path(),
            ),
            (config.log_dir.as_path(), config.log_trash.as_path()),
        ];
        let not_siblings = pairs
            .iter()
            .filter(|(wiped, trash)| wiped.parent() != trash.parent() || wiped == trash)
            .count();
        assert_eq!(not_siblings, 0);
    }
}
