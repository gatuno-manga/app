//! `UniFFI` bindings of the `gatuno-settings` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `settings` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Settings {
    _inner: gatuno_settings::Settings,
    _gate: Gate,
}

impl Settings {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_settings::Settings::build(),
            _gate: gate,
        }
    }
}
