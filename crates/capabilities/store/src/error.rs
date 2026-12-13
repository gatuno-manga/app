//! The typed errors of the store.

use thiserror::Error;

/// What can go wrong opening the store or running its migrations.
///
/// No message crosses the FFI: the caller maps the variant to a code.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The store directory cannot be created or is not a directory.
    #[error("the store directory is unavailable")]
    DirectoryUnavailable(#[source] std::io::Error),
    /// The database file cannot be opened or configured.
    #[error("the database cannot be opened")]
    OpenFailed(#[source] rusqlite::Error),
    /// Two sets carry the same name.
    #[error("two migration sets are named {set}")]
    DuplicateSet {
        /// The repeated set name.
        set: &'static str,
    },
    /// A set lists an `after` entry that is not a set of the same tier in the composition.
    #[error("migration set {set} comes after {after}, which is not a set of its tier")]
    UnknownDependency {
        /// The set with the entry.
        set: &'static str,
        /// The name it lists.
        after: &'static str,
    },
    /// The `after` entries of the sets of one tier form a cycle.
    #[error("the migration sets of a tier come after each other in a cycle")]
    CyclicDependency,
    /// A set's versions are not strictly increasing from 1.
    #[error("migration set {set} has versions that are not strictly increasing from 1")]
    InvalidVersions {
        /// The set with the bad versions.
        set: &'static str,
    },
    /// A table of a set has a foreign key to a table of another set.
    #[error("table {table} of set {set} has a foreign key to {parent}, outside the set")]
    ForeignKeyAcrossSets {
        /// The set that owns the table.
        set: &'static str,
        /// The table with the foreign key.
        table: String,
        /// The table it points to.
        parent: String,
    },
    /// A migration failed. Its transaction is rolled back: the set stays at the previous version.
    #[error("migration {version} of set {set} failed")]
    MigrationFailed {
        /// The set being migrated.
        set: &'static str,
        /// The version that failed.
        version: u32,
        /// The `SQLite` error.
        #[source]
        source: rusqlite::Error,
    },
    /// The database is at a newer version of a set than this build knows.
    #[error("set {set} is at version {found} in the database, newer than {known}")]
    DatabaseNewer {
        /// The set.
        set: &'static str,
        /// The version in the database.
        found: u32,
        /// The newest version this build knows.
        known: u32,
    },
    /// The version table cannot be read or written.
    #[error("the migration version table failed")]
    VersionTableFailed(#[source] rusqlite::Error),
}
