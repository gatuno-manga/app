//! `UniFFI` bindings of the `gatuno-downloads` crate.
//!
//! Empty until a task exports the queue: `gatuno-downloads` has Rust callers only (book details,
//! settings, the reader), and records, objects and error mapping for Kotlin go here and in no
//! other file.

use crate::gate::Gate;

/// The `downloads` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Downloads {
    _inner: gatuno_downloads::Downloads,
    _gate: Gate,
}

impl Downloads {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, wiring: gatuno_downloads::Wiring) -> Self {
        Self {
            _inner: gatuno_downloads::Downloads::build(wiring),
            _gate: gate,
        }
    }
}
