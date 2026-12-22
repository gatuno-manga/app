//! `UniFFI` bindings of the `gatuno-account` crate. #415 fills this file (the watchable profile summary).
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `account` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Account {
    _inner: gatuno_account::Account,
    _gate: Gate,
}

impl Account {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_account::Account::build(),
            _gate: gate,
        }
    }
}
