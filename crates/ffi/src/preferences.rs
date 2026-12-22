//! `UniFFI` bindings of the `gatuno-preferences` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `preferences` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Preferences {
    _inner: gatuno_preferences::Preferences,
    _gate: Gate,
}

impl Preferences {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_preferences::Preferences::build(),
            _gate: gate,
        }
    }
}
