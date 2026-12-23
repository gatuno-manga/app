//! `UniFFI` bindings of the `gatuno-book-requests` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `book-requests` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct BookRequests {
    _inner: gatuno_book_requests::BookRequests,
    _gate: Gate,
}

impl BookRequests {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_book_requests::BookRequests::build(),
            _gate: gate,
        }
    }
}
