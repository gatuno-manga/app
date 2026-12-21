//! `UniFFI` bindings of the `gatuno-http` crate.
//!
//! Empty until `Core` (#380) wires the crate: `gatuno_http::Http::build` needs the session, the
//! base URL and the device id, which `Core` has. Records, objects and error mapping go here and
//! in no other file.

/// The `http` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Http {}

impl Http {
    /// Builds the object. It wraps nothing yet: `Core` (#380) wires `gatuno_http::Http`.
    pub(crate) const fn build() -> Self {
        Self {}
    }
}
