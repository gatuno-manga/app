//! `UniFFI` bindings of the `gatuno-content` crate.
//!
//! Empty until a feature needs a book over the FFI: `gatuno-content` has Rust callers only
//! (`progress`, `downloads`, the features), and records, objects and error mapping for Kotlin
//! go here and in no other file.

use std::sync::Arc;

use crate::gate::Gate;

/// The `content` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Content {
    inner: Arc<gatuno_content::Content>,
    _gate: Gate,
}

impl Content {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, wiring: gatuno_content::Wiring) -> Self {
        Self {
            inner: Arc::new(gatuno_content::Content::build(wiring)),
            _gate: gate,
        }
    }

    /// The crate's object, for the crates built over it.
    pub(crate) fn inner(&self) -> Arc<gatuno_content::Content> {
        Arc::clone(&self.inner)
    }
}
