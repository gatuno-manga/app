//! `UniFFI` bindings of the `gatuno-app-lock` crate.
//!
//! It exports no command yet: the settings page (#595) adds its object, records and error mapping
//! here and in no other file. The crate's "prove the user" call is for that page's rules in Rust.

use crate::gate::Gate;
use crate::start::{Feature, Over};

/// The `app-lock` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct AppLock {
    _inner: gatuno_app_lock::AppLock,
    _gate: Gate,
}

impl Feature for AppLock {
    /// Over the device, whose gate opens every prompt.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        Self {
            _inner: gatuno_app_lock::AppLock::build(over.capabilities.device.inner()),
            _gate: gate,
        }
    }
}
