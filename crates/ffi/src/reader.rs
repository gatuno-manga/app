//! `UniFFI` bindings of the `gatuno-reader` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `reader` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Reader {
    _inner: gatuno_reader::Reader,
    _gate: Gate,
}

impl Reader {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_reader::Reader::build(),
            _gate: gate,
        }
    }
}
