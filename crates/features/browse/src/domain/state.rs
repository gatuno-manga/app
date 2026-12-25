//! What the books list screen shows.

use gatuno_content::{Book, ContentError};
use gatuno_core::ErrorCode;

use crate::domain::filter::{ActiveFilter, Filter, SensitiveClass};
use crate::domain::labels::Options;
use crate::domain::launch::FocusRequest;
use crate::domain::layout::Layout;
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

/// How many pages in a row the list asks for on its own when the sensitive-content setting
/// hides every book of them.
pub const HIDDEN_RUN: u32 = 5;

/// Whether the list has a page after the last one loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum More {
    /// Load more appends the next page.
    Available,
    /// There is a next page, but the last [`HIDDEN_RUN`] had nothing to show: all their books
    /// are hidden by the sensitive-content setting. The list stopped asking on its own, so the
    /// screen offers load more as an action and not on a scroll, also when no book is listed:
    /// that is not "no book matches".
    OnRequest,
    /// The last page is loaded.
    Exhausted,
}

/// Where the list is in loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// The first books of the query are loading and none is shown.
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
    /// The first page failed, or a later one while no book is listed. The books of an earlier
    /// answer, if any, stay.
    Failed(Failure),
}

/// The filter sheet while it is open: the draft and what it chooses from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// The draft. The list does not follow it until Apply.
    pub draft: Filter,
    /// The values of the draft, with the names of the tags and authors. None is an empty draft,
    /// with nothing to clear.
    pub chosen: Vec<ActiveFilter>,
    /// The tags.
    pub tags: Options,
    /// The authors.
    pub authors: Options,
    /// The sensitive-content classes on offer: none while the setting hides sensitive content,
    /// because `content` then asks for safe books only, whatever is chosen (`BOOK-C9`).
    pub classes: Vec<SensitiveClass>,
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
    /// How many books match, as the last answer said. In a search the server counts the books
    /// the sensitive-content setting hides too, so it can be more than the list ever shows.
    pub total: u32,
    /// Where the list is in loading.
    pub load: Load,
    /// The applied filter values, one per chip (`BOOK-C6`).
    pub active: Vec<ActiveFilter>,
    /// The filter sheet, while it is open.
    pub sheet: Option<Sheet>,
    /// The layout choice of the device, `None` until it is read from the store (`BOOK-C8`).
    pub layout: Option<Layout>,
    /// The focus a launch intent asked for, until the screen says it took it (`BOOK-C10`).
    pub focus: Option<FocusRequest>,
    /// The nonce of the last launch intent applied, for the caller to save.
    pub applied_launch: Option<u64>,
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
            active: Vec::new(),
            sheet: None,
            layout: None,
            focus: None,
            applied_launch: None,
        }
    }
}
