//! `UniFFI` bindings of the `gatuno-home` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `home` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Home {
    _inner: gatuno_home::Home,
    _gate: Gate,
}

impl Home {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_home::Home::build(),
            _gate: gate,
        }
    }
}
