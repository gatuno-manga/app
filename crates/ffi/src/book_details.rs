//! `UniFFI` bindings of the `gatuno-book-details` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use crate::gate::Gate;

/// The `book-details` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct BookDetails {
    _inner: gatuno_book_details::BookDetails,
    _gate: Gate,
}

impl BookDetails {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_book_details::BookDetails::build(),
            _gate: gate,
        }
    }
}
