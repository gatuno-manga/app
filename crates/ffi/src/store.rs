//! `UniFFI` bindings of the `gatuno-store` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use std::path::Path;
use std::sync::Arc;

use gatuno_store::{Database, MigrationSet};

use crate::gate::Gate;
use crate::init_error::InitError;

/// The `store` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Store {
    database: Arc<Database>,
    _gate: Gate,
}

impl Store {
    /// Opens the store in `directory` and migrates every set.
    pub(crate) fn open(
        gate: Gate,
        directory: &Path,
        sets: &[MigrationSet],
    ) -> Result<Self, InitError> {
        Ok(Self {
            database: Arc::new(Database::open(directory, sets)?),
            _gate: gate,
        })
    }

    /// The open store, for the crates that own tables.
    pub(crate) fn database(&self) -> Arc<Database> {
        Arc::clone(&self.database)
    }
}
