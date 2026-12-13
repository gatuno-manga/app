//! The rule that no foreign key crosses two sets.

use rusqlite::Connection;

use crate::{MigrationSet, StoreError};

/// Checks that every foreign key of a set's tables points at a table of the same set.
///
/// The set is applied alone to a scratch in-memory database. `SQLite` accepts a foreign key to a missing
/// table, so a reference to another crate's table shows up as a parent outside the set.
///
/// # Errors
///
/// [`StoreError::ForeignKeyAcrossSets`], or [`StoreError::MigrationFailed`] when the set's own
/// SQL fails.
pub fn check_isolated(set: &MigrationSet) -> Result<(), StoreError> {
    let scratch = Connection::open_in_memory().map_err(StoreError::OpenFailed)?;
    set.migrations().iter().try_for_each(|step| {
        scratch
            .execute_batch(step.sql)
            .map_err(|source| StoreError::MigrationFailed {
                set: set.name(),
                version: step.version,
                source,
            })
    })?;
    let tables = names(
        &scratch,
        "SELECT name FROM sqlite_master WHERE type = 'table'",
    )?;
    tables.iter().try_for_each(|table| {
        foreign_parent(&scratch, table, &tables)?
            .map_or(Ok(()), |parent| reject(set, table, parent))
    })
}

fn reject(set: &MigrationSet, table: &str, parent: String) -> Result<(), StoreError> {
    Err(StoreError::ForeignKeyAcrossSets {
        set: set.name(),
        table: table.to_owned(),
        parent,
    })
}

/// The first table a foreign key of `table` points at that is not in `tables`.
fn foreign_parent(
    scratch: &Connection,
    table: &str,
    tables: &[String],
) -> Result<Option<String>, StoreError> {
    let quoted = table.replace('\'', "''");
    let parents = names(
        scratch,
        &format!("SELECT \"table\" FROM pragma_foreign_key_list('{quoted}')"),
    )?;
    Ok(parents.into_iter().find(|parent| !tables.contains(parent)))
}

fn names(connection: &Connection, sql: &str) -> Result<Vec<String>, StoreError> {
    let mut statement = connection.prepare(sql).map_err(StoreError::OpenFailed)?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(StoreError::OpenFailed)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::OpenFailed)
}
