//! What the books list screen shows.

use gatuno_content::{Book, ContentError};
use gatuno_core::ErrorCode;

use crate::domain::query::Query;

/// Why a page was not loaded. A typed code, never text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The server cannot be reached and nothing on this device answers (`BOOK-O4`).
    Offline,
    /// The request failed with a shared code.
    Code(ErrorCode),
}

impl From<ContentError> for Failure {
    fn from(error: ContentError) -> Self {
        match error {
            ContentError::Offline => Self::Offline,
            ContentError::Failed(code) => Self::Code(code),
        }
    }
}

/// Whether the list has a page after the last one loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum More {
    /// Load more appends the next page.
    Available,
    /// The last page is loaded.
    Exhausted,
}

/// Where the list is in loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// The first page of the query is loading and no book is shown.
    Loading,
    /// The first page loads again and the books of the last answer stay (`BOOK-C2`).
    Refreshing,
    /// Nothing is loading.
    Ready(More),
    /// The next page is loading.
    LoadingMore,
    /// The next page failed: the books stay and Retry asks for it again; it is not tried again on
    /// its own (`BOOK-C2`).
    AppendFailed(Failure),
    /// The first page failed. The books of an earlier answer, if any, stay.
    Failed(Failure),
}

/// The state of the books list screen.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The query the list answers, as the user last set it: it changes at once, before the
    /// books of the new query arrive.
    pub query: Query,
    /// The books loaded so far, in order. Each already went through the sensitive-content rule
    /// of `content`.
    pub books: Vec<Book>,
    /// How many books match, as the last answer said.
    pub total: u32,
    /// Where the list is in loading.
    pub load: Load,
}

impl State {
    /// The state of a list that just opened on `query`.
    #[must_use]
    pub const fn opening(query: Query) -> Self {
        Self {
            query,
            books: Vec::new(),
            total: 0,
            load: Load::Loading,
        }
    }
}
