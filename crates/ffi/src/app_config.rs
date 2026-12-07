//! `UniFFI` bindings of the `config` module of the app crate: the record the shell builds.
//!
//! The directory newtypes cross as Kotlin value classes (`crossing_newtypes!` in `core.rs`).
//! The record holds no logic; the conversion below only renames it to the app crate's.

use gatuno_app::config::{
    BootstrapDir, Config, CoverDir, DownloadDir, LogDir, PageCacheDir, SettingsFile, StoreDir,
    TrashDir,
};
use gatuno_core::DeviceId;

/// The paths and the device id candidate the shell hands to `Core`.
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        };
        let config = Config::from(record.clone());
        assert_eq!(config.store_dir, record.store_dir);
        assert_eq!(config.log_trash, record.log_trash);
        assert_eq!(config.device_id_candidate, record.device_id_candidate);
    }
}
