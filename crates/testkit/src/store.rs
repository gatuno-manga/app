//! An in-memory store for tests of the crates that own migration sets.

use gatuno_store::{Database, MigrationSet, StoreError};

/// Opens an in-memory store with the chosen sets migrated in composition order.
///
/// # Errors
///
/// The errors of [`Database::open_in_memory`]: a bad set list or a failing migration.
pub fn in_memory_store(sets: &[MigrationSet]) -> Result<Database, StoreError> {
    Database::open_in_memory(sets)
}
