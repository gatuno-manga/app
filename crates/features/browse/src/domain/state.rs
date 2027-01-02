//! What the books list screen shows.

use std::collections::HashMap;

use gatuno_content::{Book, ContentError};
use gatuno_core::{BookId, ErrorCode};
use gatuno_progress::Reading;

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

/// Where the listed books come from. A list is never a mix of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The server.
    Server,
    /// This device, because the server could not be reached: only books it has seen, with local
    /// totals (`BOOK-O1`).
    Cache,
}

/// What the list says of being offline (`BOOK-O2` to `BOOK-O4`). It stays during a refresh or a
/// Retry, until the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Notice {
    /// The books are the saved ones.
    Saved,
    /// The books are the saved ones and the last of them is listed.
    EndOfSaved,
    /// Books are saved on this device, and none matches the query.
    NoMatch,
    /// No book was ever saved on this device.
    NothingSaved,
    /// The books are of the server, which stopped answering: load more does nothing. The refresh
    /// command asks the server again and else shows the saved books. It also shows when the last
    /// page is loaded, because that way to the saved books is still there.
    PagingPaused,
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
    /// Grows whenever `tags` or `authors` changes, also while the sheet is closed, so a reader can
    /// tell without a comparison of thousands of options that it has them already.
    pub options_revision: u64,
    /// The sensitive-content classes on offer: none while the setting hides sensitive content,
    /// because `content` then asks for safe books only, whatever is chosen (`BOOK-C9`).
    pub classes: Vec<SensitiveClass>,
    /// The year the user entered, while it is not one the filter takes (1 to
    /// [`LAST_YEAR`](crate::domain::LAST_YEAR)). The draft then has no year.
    pub refused_year: Option<u32>,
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
    /// What the card of each listed book says of the reading (`BOOK-C24`), for the user of the
    /// session. A book that is not in it says nothing.
    pub readings: HashMap<BookId, Reading>,
    /// How many books match, as the last answer said: of all the books of the server, or of those
    /// saved on this device (see `source`). In a search the server counts the books
    /// the sensitive-content setting hides too, so it can be more than the list ever shows.
    pub total: u32,
    /// Where the list is in loading.
    pub load: Load,
    /// Where the books come from; for an empty list, who said that none matches. `None` until an
    /// answer came.
    pub source: Option<Source>,
    /// What the list says of being offline; `None` when it has nothing to say.
    pub notice: Option<Notice>,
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
    pub fn opening(query: Query) -> Self {
        Self {
            query,
            books: Vec::new(),
            readings: HashMap::new(),
            total: 0,
            load: Load::Loading,
            source: None,
            notice: None,
            active: Vec::new(),
            sheet: None,
            layout: None,
            focus: None,
            applied_launch: None,
        }
    }
}
