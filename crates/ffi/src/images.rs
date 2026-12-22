//! `UniFFI` bindings of the `gatuno-images` crate. #375 fills this file (the path request, its cancel and its typed failures, which the Coil fetcher of #396 calls).
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `images` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Images {
    _inner: gatuno_images::Images,
    _gate: Gate,
}

impl Images {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_images::Images::build(),
            _gate: gate,
        }
    }
}
