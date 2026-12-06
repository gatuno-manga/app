//! `UniFFI` bindings of the `gatuno-http` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

/// The `http` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Http {
    _inner: gatuno_http::Http,
}

impl Http {
    /// Builds the object over the crate's own.
    pub(crate) const fn build() -> Self {
        Self {
            _inner: gatuno_http::Http::build(),
        }
    }
}
