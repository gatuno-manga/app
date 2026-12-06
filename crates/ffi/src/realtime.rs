//! `UniFFI` bindings of the `gatuno-realtime` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

/// The `realtime` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Realtime {
    _inner: gatuno_realtime::Realtime,
}

impl Realtime {
    /// Builds the object over the crate's own.
    pub(crate) const fn build() -> Self {
        Self {
            _inner: gatuno_realtime::Realtime::build(),
        }
    }
}
