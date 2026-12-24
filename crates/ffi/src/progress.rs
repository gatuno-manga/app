//! `UniFFI` bindings of the `gatuno-progress` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use std::sync::Arc;

use gatuno_store::Database;

use gatuno_session::Session;

use crate::gate::Gate;

/// The `progress` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Progress {
    inner: Arc<gatuno_progress::Progress>,
    _gate: Gate,
}

impl Progress {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            inner: Arc::new(gatuno_progress::Progress::build(database, session)),
            _gate: gate,
        }
    }

    /// The crate's object, for the crates built over it (the reader reports to it) and for the
    /// sign-out sequence of the app crate.
    pub(crate) fn inner(&self) -> Arc<gatuno_progress::Progress> {
        Arc::clone(&self.inner)
    }
}
