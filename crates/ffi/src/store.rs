//! `UniFFI` bindings of the `gatuno-store` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

/// The `store` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Store {
    _inner: gatuno_store::Store,
}

impl Store {
    /// Builds the object over the crate's own.
    pub(crate) const fn build() -> Self {
        Self {
            _inner: gatuno_store::Store::build(),
        }
    }
}
