//! `UniFFI` bindings of the `config` module of the app crate: the record the shell builds.
//!
//! The directory newtypes cross as Kotlin value classes (`crossing_newtypes!` in `core.rs`).
//! The record holds no logic; the conversion below only renames it to the app crate's.

use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use std::sync::Arc;

use gatuno_core::DeviceId;
use gatuno_device::StartValues;

use crate::device::{BiometricPrompt, Device};
#[cfg(test)]
use crate::session::{SecretAddress, SecretOwner, SecretStoreFailure};
use crate::session::{SecretStore, Session};

/// The paths and the device id candidate the shell hands to `Core`.
///
/// A callback of the record (`secret_store`, `biometric_prompt`) never calls the `Core`
/// accessor of the shell: Rust calls it while `Core` is still being built, so the accessor
/// would wait for the very start that is waiting for the callback (#564).
#[derive(Debug, Clone, uniffi::Record)]
pub struct AppConfig {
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
    /// The device id the shell derived from the platform; used on the first start only.
    pub device_id_candidate: DeviceId,
    /// The secret store over the Android Keystore (#383).
    pub secret_store: Arc<dyn SecretStore>,
    /// The biometric prompt over `BiometricPrompt` (#544).
    pub biometric_prompt: Arc<dyn BiometricPrompt>,
    /// The lifecycle, network and "device can authenticate" values at start (#544).
    pub device_start: StartValues,
}

impl From<AppConfig> for Config {
    fn from(record: AppConfig) -> Self {
        Self {
            bootstrap_dir: record.bootstrap_dir,
            settings_file: record.settings_file,
            store_dir: record.store_dir,
            cover_dir: record.cover_dir,
            page_cache_dir: record.page_cache_dir,
            download_dir: record.download_dir,
            log_dir: record.log_dir,
            store_trash: record.store_trash,
            cover_trash: record.cover_trash,
            page_cache_trash: record.page_cache_trash,
            download_trash: record.download_trash,
            log_trash: record.log_trash,
            device_id_candidate: record.device_id_candidate,
            secret_store: Session::secret_store(record.secret_store),
            biometric_prompt: Device::port(record.biometric_prompt),
            device_start: record.device_start,
        }
    }
}

#[cfg(test)]
#[derive(Debug)]
struct NoStore;

#[cfg(test)]
impl SecretStore for NoStore {
    fn read(&self, _: SecretAddress) -> Result<Option<Vec<u8>>, SecretStoreFailure> {
        Ok(None)
    }
    fn write(&self, _: SecretAddress, _: Vec<u8>) -> Result<(), SecretStoreFailure> {
        Ok(())
    }
    fn delete(&self, _: SecretAddress) -> Result<(), SecretStoreFailure> {
        Ok(())
    }
    fn clear_owner(&self, _: SecretOwner) -> Result<(), SecretStoreFailure> {
        Ok(())
    }
}

#[cfg(test)]
#[derive(Debug)]
struct NoPrompt;

#[cfg(test)]
#[async_trait::async_trait]
impl BiometricPrompt for NoPrompt {
    async fn prompt(
        &self,
        _: gatuno_device::CredentialFallback,
    ) -> Result<gatuno_device::PromptOutcome, crate::device::PromptFailure> {
        Ok(gatuno_device::PromptOutcome::NoUi)
    }
}

#[cfg(test)]
mod tests {
    use gatuno_device::{AppState, CanAuthenticate, ElapsedRealtime, Lifecycle, NetworkKind};

    use super::*;

    fn start_values() -> StartValues {
        StartValues {
            lifecycle: Lifecycle {
                state: AppState::Background,
                elapsed: ElapsedRealtime::from_millis(5),
            },
            network: NetworkKind::None,
            can_authenticate: CanAuthenticate::Nothing,
        }
    }

    #[test]
    fn the_record_converts_to_the_app_crates_without_changing_a_path() {
        let record = AppConfig {
            bootstrap_dir: BootstrapDir::new("/d/boot"),
            settings_file: SettingsFile::new("/d/settings/settings.json"),
            store_dir: StoreDir::new("/d/store"),
            cover_dir: CoverDir::new("/d/covers"),
            page_cache_dir: PageCacheDir::new("/d/pages"),
            download_dir: DownloadDir::new("/d/downloads"),
            log_dir: LogDir::new("/d/logs"),
            store_trash: TrashDir::new("/d/store.trash"),
            cover_trash: TrashDir::new("/d/covers.trash"),
            page_cache_trash: TrashDir::new("/d/pages.trash"),
            download_trash: TrashDir::new("/d/downloads.trash"),
            log_trash: TrashDir::new("/d/logs.trash"),
            device_id_candidate: DeviceId::new("123e4567-e89b-12d3-a456-426614174000").unwrap(),
            secret_store: Arc::new(super::NoStore),
            biometric_prompt: Arc::new(super::NoPrompt),
            device_start: start_values(),
        };
        let config = Config::from(record.clone());
        assert_eq!(config.store_dir, record.store_dir);
        assert_eq!(config.log_trash, record.log_trash);
        assert_eq!(config.device_id_candidate, record.device_id_candidate);
        assert_eq!(config.device_start, record.device_start);
    }
}
