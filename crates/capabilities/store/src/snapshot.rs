//! The schema snapshot of a release: written from a list of sets, read back into a store file.
//!
//! The file is SQL. Header lines `-- set <name> <version>` record each set's version, and the
//! rest is the `CREATE` statements in creation order. It holds the schema only; a test adds
//! the rows.

use rusqlite::Connection;

use crate::database::{DATABASE_FILE, Database};
use crate::order::composition_order;
use crate::{MigrationSet, StoreError};

const HEADER: &str = "-- set ";

/// Renders the schema the sets produce, on an in-memory store.
///
/// # Errors
///
/// The errors of [`Database::open_in_memory`] and [`StoreError::VersionTableFailed`].
pub fn render(sets: &[MigrationSet]) -> Result<String, StoreError> {
    let database = Database::open_in_memory(sets)?;
    let headers = composition_order(sets)?
        .iter()
        .map(|set| header(&database, set))
        .collect::<Result<Vec<_>, _>>()?;
    let statements = schema(&database)?;
    Ok(format!(
        "{}\n{}\n",
        headers.join("\n"),
        statements.join("\n")
    ))
}

fn header(database: &Database, set: &MigrationSet) -> Result<String, StoreError> {
    let version = database.version(set.name())?.unwrap_or(0);
    Ok(format!("{HEADER}{} {version}", set.name()))
}

fn schema(database: &Database) -> Result<Vec<String>, StoreError> {
    let connection = database.connection();
    let mut statement = connection
        .prepare(
            "SELECT sql || ';' FROM sqlite_master WHERE sql IS NOT NULL \
             AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '\\_gatuno\\_%' ESCAPE '\\' ORDER BY rowid",
        )
        .map_err(StoreError::OpenFailed)?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(StoreError::OpenFailed)?;
    let collected = rows.collect::<Result<Vec<_>, _>>();
    drop(statement);
    drop(connection);
    collected.map_err(StoreError::OpenFailed)
}

/// Writes a store file in `directory` with the schema and versions of a snapshot.
///
/// # Errors
///
/// [`StoreError::DirectoryUnavailable`] and [`StoreError::OpenFailed`].
pub fn restore(directory: &std::path::Path, snapshot: &str) -> Result<(), StoreError> {
    std::fs::create_dir_all(directory).map_err(StoreError::DirectoryUnavailable)?;
    let connection =
        Connection::open(directory.join(DATABASE_FILE)).map_err(StoreError::OpenFailed)?;
    connection
        .execute_batch(
            "CREATE TABLE _gatuno_migrations (name TEXT PRIMARY KEY NOT NULL, version INTEGER NOT NULL)",
        )
        .and_then(|()| connection.execute_batch(snapshot))
        .map_err(StoreError::OpenFailed)?;
    snapshot
        .lines()
        .filter_map(|line| line.strip_prefix(HEADER)?.split_once(' '))
        .try_for_each(|(name, version)| {
            connection
                .execute(
                    "INSERT INTO _gatuno_migrations (name, version) VALUES (?1, ?2)",
                    (name, version),
                )
                .map(drop)
                .map_err(StoreError::OpenFailed)
        })
}
