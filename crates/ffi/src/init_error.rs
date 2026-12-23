//! The typed error of the start path (#380). It is this crate's own error, not part of the
//! shared codes: the init-error screen of #564 shows one string per cause.

use gatuno_app::recovery::RecoveryError;
use gatuno_store::{StoreError, rusqlite};

/// Why `Core` could not be built. A task that adds a start step that can fail adds its variant
/// here and its string in the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum InitError {
    /// Startup recovery could not finish.
    #[error("recovery failed")]
    RecoveryFailed {
        /// What stopped it.
        reason: RecoveryError,
    },
    /// The bootstrap file cannot be read.
    #[error("the bootstrap file is unreadable")]
    BootstrapUnreadable,
    /// The store cannot be opened: an I/O error or a full disk.
    #[error("storage unavailable")]
    StorageUnavailable,
    /// The store opened and could not be migrated.
    #[error("migration failed")]
    MigrationFailed,
    /// The secret store could not answer, or a pending session clear failed.
    #[error("secret store unavailable")]
    SecretStoreUnavailable,
    /// The network stack cannot be set up: the runtime or the TLS client.
    #[error("network unavailable")]
    NetworkUnavailable,
}

/// The causes of a failed recovery. Declared again here so `UniFFI` implements its traits for
/// the crate's type itself; the compiler checks that the list matches.
#[uniffi::remote(Enum)]
pub enum RecoveryError {
    StorageFull,
    InputOutput,
    SecretStoreUnavailable,
}

/// Whether `SQLite` failed for the storage under it and not for what it was asked.
fn is_storage_failure(source: &rusqlite::Error) -> bool {
    matches!(
        source.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DiskFull | rusqlite::ErrorCode::SystemIoFailure)
    )
}

impl From<StoreError> for InitError {
    fn from(error: StoreError) -> Self {
        use StoreError::{DirectoryUnavailable, MigrationFailed, OpenFailed, VersionTableFailed};
        match error {
            DirectoryUnavailable(_) | OpenFailed(_) => Self::StorageUnavailable,
            MigrationFailed { source, .. } | VersionTableFailed(source) => while_migrating(&source),
            _ => Self::MigrationFailed,
        }
    }
}

/// The cause of a failure while migrating: the storage under `SQLite`, or the migration.
fn while_migrating(source: &rusqlite::Error) -> InitError {
    if is_storage_failure(source) {
        return InitError::StorageUnavailable;
    }
    InitError::MigrationFailed
}

#[cfg(test)]
mod tests {
    use gatuno_store::{StoreError, rusqlite};

    use super::InitError;

    fn sqlite(code: i32) -> rusqlite::Error {
        rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None)
    }

    #[test]
    fn a_full_disk_during_a_migration_is_storage_and_bad_sql_is_migration() {
        let failed = |source| StoreError::MigrationFailed {
            set: "set",
            version: 1,
            source,
        };
        assert_eq!(
            InitError::from(failed(sqlite(rusqlite::ffi::SQLITE_FULL))),
            InitError::StorageUnavailable
        );
        assert_eq!(
            InitError::from(failed(sqlite(rusqlite::ffi::SQLITE_ERROR))),
            InitError::MigrationFailed
        );
    }
}
