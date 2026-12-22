//! `UniFFI` bindings of the `gatuno-authentication` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `authentication` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Authentication {
    _inner: gatuno_authentication::Authentication,
    _gate: Gate,
}

impl Authentication {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_authentication::Authentication::build(),
            _gate: gate,
        }
    }
}
