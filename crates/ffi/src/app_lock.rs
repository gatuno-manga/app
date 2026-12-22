//! `UniFFI` bindings of the `gatuno-app-lock` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `app-lock` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct AppLock {
    _inner: gatuno_app_lock::AppLock,
    _gate: Gate,
}

impl AppLock {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_app_lock::AppLock::build(),
            _gate: gate,
        }
    }
}
