//! `UniFFI` bindings of the `gatuno-progress` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `progress` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Progress {
    _inner: gatuno_progress::Progress,
    _gate: Gate,
}

impl Progress {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_progress::Progress::build(),
            _gate: gate,
        }
    }
}
