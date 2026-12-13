//! The open store: one `SQLite` file in the store directory with every set migrated.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};

use crate::foreign_keys::check_isolated;
use crate::order::composition_order;
use crate::{Migration, MigrationSet, StoreError};

/// The database file name inside the store directory.
pub const DATABASE_FILE: &str = "gatuno.db";

/// How long a connection waits on a lock before it gives up.
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

const VERSION_TABLE: &str = "_gatuno_migrations";

/// An open store with every migration set applied.
///
/// Its `SQLite` file and the `-wal` and `-shm` files `SQLite` keeps beside it live in the
/// directory given to [`Database::open`] and nowhere else.
#[derive(Debug)]
pub struct Database {
    connection: Mutex<Connection>,
}

impl Database {
    /// Opens the store in `directory`, creating the directory and the file on the first open,
    /// then migrates every set in [`composition_order`].
    ///
    /// # Errors
    ///
    /// [`StoreError::DirectoryUnavailable`] and [`StoreError::OpenFailed`] for the file, the
    /// ordering and foreign-key errors for bad sets, and [`StoreError::MigrationFailed`] or
    /// [`StoreError::DatabaseNewer`] while migrating. A failed migration leaves its set at
    /// the previous version.
    pub fn open(directory: &Path, sets: &[MigrationSet]) -> Result<Self, StoreError> {
        let ordered = validated(sets)?;
        std::fs::create_dir_all(directory).map_err(StoreError::DirectoryUnavailable)?;
        let connection =
            Connection::open(directory.join(DATABASE_FILE)).map_err(StoreError::OpenFailed)?;
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .and_then(|()| connection.pragma_update(None, "synchronous", "NORMAL"))
            .map_err(StoreError::OpenFailed)?;
        Self::prepare(connection, &ordered)
    }

    /// Opens a store in memory, for tests of the crates that own sets.
    ///
    /// # Errors
    ///
    /// The ordering, foreign-key and migration errors of [`Database::open`].
    #[cfg(feature = "test-support")]
    pub fn open_in_memory(sets: &[MigrationSet]) -> Result<Self, StoreError> {
        let ordered = validated(sets)?;
        let connection = Connection::open_in_memory().map_err(StoreError::OpenFailed)?;
        Self::prepare(connection, &ordered)
    }

    fn prepare(mut connection: Connection, ordered: &[MigrationSet]) -> Result<Self, StoreError> {
        connection
            .busy_timeout(BUSY_TIMEOUT)
            .and_then(|()| connection.pragma_update(None, "foreign_keys", true))
            .map_err(StoreError::OpenFailed)?;
        connection
            .execute_batch(&format!(
                "CREATE TABLE IF NOT EXISTS {VERSION_TABLE} \
                 (name TEXT PRIMARY KEY NOT NULL, version INTEGER NOT NULL)"
            ))
            .map_err(StoreError::VersionTableFailed)?;
        ordered
            .iter()
            .try_for_each(|set| migrate(&mut connection, set))?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    /// Locks the connection for one use. Hold the guard briefly and never across an await.
    pub fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The version a set is at, `None` when it never ran.
    ///
    /// # Errors
    ///
    /// [`StoreError::VersionTableFailed`] when the version table cannot be read.
    pub fn version(&self, set: &str) -> Result<Option<u32>, StoreError> {
        read_version(&self.connection(), set)
    }
}

fn validated(sets: &[MigrationSet]) -> Result<Vec<MigrationSet>, StoreError> {
    let ordered = composition_order(sets)?;
    ordered.iter().try_for_each(|set| {
        set.check_versions()?;
        check_isolated(set)
    })?;
    Ok(ordered)
}

fn read_version(connection: &Connection, set: &str) -> Result<Option<u32>, StoreError> {
    connection
        .query_row(
            &format!("SELECT version FROM {VERSION_TABLE} WHERE name = ?1"),
            [set],
            |row| row.get::<_, u32>(0),
        )
        .optional()
        .map_err(StoreError::VersionTableFailed)
}

fn migrate(connection: &mut Connection, set: &MigrationSet) -> Result<(), StoreError> {
    let current = read_version(connection, set.name())?.unwrap_or(0);
    if current > set.latest() {
        return Err(StoreError::DatabaseNewer {
            set: set.name(),
            found: current,
            known: set.latest(),
        });
    }
    set.migrations()
        .iter()
        .filter(|step| step.version > current)
        .try_for_each(|step| apply(connection, set, step))
}

/// Runs one step and records its version in one transaction, so a failure changes nothing.
fn apply(
    connection: &mut Connection,
    set: &MigrationSet,
    step: &Migration,
) -> Result<(), StoreError> {
    let failed = |source| StoreError::MigrationFailed {
        set: set.name(),
        version: step.version,
        source,
    };
    let transaction = connection.transaction().map_err(failed)?;
    transaction.execute_batch(step.sql).map_err(failed)?;
    transaction
        .execute(
            &format!(
                "INSERT INTO {VERSION_TABLE} (name, version) VALUES (?1, ?2) \
                 ON CONFLICT(name) DO UPDATE SET version = excluded.version"
            ),
            (set.name(), step.version),
        )
        .map_err(failed)?;
    transaction.commit().map_err(failed)
}
