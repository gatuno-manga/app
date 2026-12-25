//! `UniFFI` bindings of the `gatuno-certificates` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;
use crate::start::{Feature, Over};

/// The `certificates` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Certificates {
    _inner: gatuno_certificates::Certificates,
    _gate: Gate,
}

impl Feature for Certificates {
    /// Over nothing yet.
    fn build(gate: Gate, _: &Over<'_>) -> Self {
        Self {
            _inner: gatuno_certificates::Certificates::build(),
            _gate: gate,
        }
    }
}
