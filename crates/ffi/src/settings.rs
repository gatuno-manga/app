//! `UniFFI` bindings of the `gatuno-settings` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;
use crate::start::{Feature, Over};

/// The `settings` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Settings {
    _inner: gatuno_settings::Settings,
    _gate: Gate,
}

impl Feature for Settings {
    /// Over nothing yet.
    fn build(gate: Gate, _: &Over<'_>) -> Self {
        Self {
            _inner: gatuno_settings::Settings::build(),
            _gate: gate,
        }
    }
}
