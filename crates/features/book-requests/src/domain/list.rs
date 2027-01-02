//! The state of the requests list and the rules of its paging.

use gatuno_core::ErrorCode;

use crate::domain::BookRequest;

/// How many requests the app asks for per page (`REQ-C1`).
pub const PAGE_SIZE: usize = 20;

/// Why a page was not loaded. Typed, never text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    /// The server cannot be reached and nothing is saved for this user (`REQ-O1`).
    #[error("offline and nothing is saved")]
    Offline,
    /// The user may not see book requests.
    #[error("forbidden")]
    Forbidden,
    /// Any other failure, with its shared code.
    #[error("the page failed: {0}")]
    Code(ErrorCode),
}

/// Where the requests shown came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The server.
    Server,
    /// This device, because the server cannot be reached: they may be out of date and there may
    /// be more.
    Saved,
    /// This device, because the server is there and said "too many requests" (#973). A list
    /// shows it as [`Source::Saved`] that failed with that code, which says why and offers Retry.
    Limited,
}

/// Whether the list goes on after the last request shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum More {
    /// Load more asks for the next page.
    Available,
    /// The server has no other request.
    Exhausted,
    /// The requests were saved on this device: only the server knows whether there are others.
    Unknown,
}

/// Where the list is in loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Load {
    /// The first page loads and there is nothing to show yet.
    Loading,
    /// The first page loads again and what was shown stays.
    Refreshing,
    /// Nothing loads.
    Ready(More),
    /// The next page loads.
    LoadingMore,
    /// The next page failed. The requests stay and Retry asks for it again.
    MoreFailed(Failure),
    /// The first page failed. The requests of an earlier answer stay.
    Failed(Failure),
}

/// The state of the requests list screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListState {
    /// The requests, the newest first.
    pub requests: Vec<BookRequest>,
    /// Where they came from; `None` until a first page was loaded.
    pub source: Option<Source>,
    /// Where the list is in loading.
    pub load: Load,
}

/// One answer: the requests of a page, and what their number says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The requests that could be read.
    pub requests: Vec<BookRequest>,
    /// How many the answer listed, the unreadable ones included.
    pub listed: usize,
    /// Where they came from.
    pub source: Source,
}

/// Whether an answer is the whole list, whatever page was asked for.
///
/// The api reads neither
/// `page` nor `limit` of `GET /book-requests/me` (it answers every request each time), so an
/// answer longer than a page is not a page.
#[must_use]
pub const fn is_whole_list(listed: usize) -> bool {
    listed > PAGE_SIZE
}

impl ListState {
    /// The state of a list that starts loading with nothing to show.
    #[must_use]
    pub const fn loading() -> Self {
        Self {
            requests: Vec::new(),
            source: None,
            load: Load::Loading,
        }
    }

    /// The first page starts to load again.
    pub fn refreshing(&mut self) {
        self.load = first_load(&self.requests);
    }

    /// A first page, or an answer that is the whole list, takes the place of what was shown.
    /// `requests` are those of the page, with the ones created since it was asked for.
    pub fn replace(&mut self, page: &Page, requests: Vec<BookRequest>) {
        self.requests = requests;
        (self.source, self.load) = match page.source {
            Source::Limited => (
                Some(Source::Saved),
                Load::Failed(Failure::Code(ErrorCode::TooManyRequests)),
            ),
            source => (Some(source), Load::Ready(after_first(page))),
        };
    }

    /// A later page. A request already shown is brought up to date where it is. A full page with
    /// nothing new ends the list too: the server is repeating itself.
    pub fn append(&mut self, page: &Page) {
        let before = self.requests.len();
        page.requests
            .iter()
            .for_each(|request| upsert(&mut self.requests, request));
        self.load = Load::Ready(after_later(page, (before, self.requests.len())));
    }

    /// Puts a request just created on top (`REQ-G1`). A list that has it already stays as it is.
    pub fn insert(&mut self, request: BookRequest) {
        insert(self, request);
    }
}

fn insert(state: &mut ListState, request: BookRequest) {
    if state
        .requests
        .iter()
        .any(|held| held.request_id == request.request_id)
    {
        return;
    }
    state.requests.insert(0, request);
    if state.load == Load::Loading {
        state.load = Load::Refreshing;
    }
}

const fn first_load(shown: &[BookRequest]) -> Load {
    if shown.is_empty() {
        Load::Loading
    } else {
        Load::Refreshing
    }
}

/// `sizes` are the lengths of the list before and after the page.
const fn after_later(page: &Page, sizes: (usize, usize)) -> More {
    if sizes.1 > sizes.0 && page.listed == PAGE_SIZE {
        More::Available
    } else {
        More::Exhausted
    }
}

const fn after_first(page: &Page) -> More {
    match page.source {
        Source::Saved | Source::Limited => More::Unknown,
        // `REQ-C2`: another page is assumed only when this one is exactly full.
        Source::Server if page.listed == PAGE_SIZE => More::Available,
        Source::Server => More::Exhausted,
    }
}

fn upsert(requests: &mut Vec<BookRequest>, request: &BookRequest) {
    match requests
        .iter_mut()
        .find(|held| held.request_id == request.request_id)
    {
        Some(held) => held.clone_from(request),
        None => requests.push(request.clone()),
    }
}
