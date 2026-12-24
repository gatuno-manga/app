//! `UniFFI` bindings of the `gatuno-downloads` crate.
//!
//! Empty until a task exports the queue: `gatuno-downloads` has Rust callers only (book details,
//! settings, the reader), and records, objects and error mapping for Kotlin go here and in no
//! other file.

use std::sync::Arc;

use crate::gate::Gate;

/// The `downloads` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Downloads {
    inner: Arc<gatuno_downloads::Downloads>,
    _gate: Gate,
}

impl Downloads {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, wiring: gatuno_downloads::Wiring) -> Self {
        Self {
            inner: Arc::new(gatuno_downloads::Downloads::build(wiring)),
            _gate: gate,
        }
    }

    /// The crate's object, for the crates built over it (the reader opens downloaded chapters).
    pub(crate) fn inner(&self) -> Arc<gatuno_downloads::Downloads> {
        Arc::clone(&self.inner)
    }
}
