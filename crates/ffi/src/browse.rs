//! `UniFFI` bindings of the `gatuno-browse` crate (#445).
//!
//! The books list screen: [`Browse::open`] builds a [`BrowseScreen`] from the destination. It has
//! a state stream, which a late subscriber starts with the current state of, and the commands
//! search, sort, load more, refresh and Retry. Rust owns the search debounce, the pages and the
//! reloads; no logic is here, only records, enums and the mapping of the typed failures. No
//! message string and no Boolean field crosses, and every name is prefixed so that none is
//! generated as `List`, `Map`, `Set`, `Result` or `Error`.
//!
//! The sort is [`BrowseListSort`], not `BrowseSort`: the app tier already exports the sorts of a
//! launch intent under that name, and the app tier maps one to the other variant by variant.

use std::sync::Arc;

use gatuno_browse::domain::{self as model, Sort};
use gatuno_content::{Book, BookType};
use gatuno_core::{BookId, ErrorCode};
use tokio::sync::watch;

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `browse` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Browse {
    inner: gatuno_browse::Browse,
    gate: Gate,
}

impl Browse {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, wiring: gatuno_browse::Wiring) -> Self {
        Self {
            inner: gatuno_browse::Browse::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl Browse {
    /// The screen of the books list: a guest can open it. It loads on its own and returns at once
    /// with the loading state, before any I/O; the caller finishes it when the screen leaves the
    /// back stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(&self) -> Result<Arc<BrowseScreen>, ErrorCode> {
        self.gate.enter()?;
        let screen = self.inner.open(model::Query::default());
        Ok(Arc::new(BrowseScreen {
            screen,
            gate: self.gate.clone(),
        }))
    }
}

/// The eight sorts of the books list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseListSort {
    /// Added, newest first.
    AddedNewest,
    /// Added, oldest first.
    AddedOldest,
    /// Title, A to Z.
    TitleAscending,
    /// Title, Z to A.
    TitleDescending,
    /// Updated, newest first.
    UpdatedNewest,
    /// Updated, oldest first.
    UpdatedOldest,
    /// Published, newest first.
    PublishedNewest,
    /// Published, oldest first.
    PublishedOldest,
}

impl From<BrowseListSort> for Sort {
    fn from(sort: BrowseListSort) -> Self {
        match sort {
            BrowseListSort::AddedNewest => Self::AddedNewest,
            BrowseListSort::AddedOldest => Self::AddedOldest,
            BrowseListSort::TitleAscending => Self::TitleAscending,
            BrowseListSort::TitleDescending => Self::TitleDescending,
            BrowseListSort::UpdatedNewest => Self::UpdatedNewest,
            BrowseListSort::UpdatedOldest => Self::UpdatedOldest,
            BrowseListSort::PublishedNewest => Self::PublishedNewest,
            BrowseListSort::PublishedOldest => Self::PublishedOldest,
        }
    }
}

impl From<Sort> for BrowseListSort {
    fn from(sort: Sort) -> Self {
        match sort {
            Sort::AddedNewest => Self::AddedNewest,
            Sort::AddedOldest => Self::AddedOldest,
            Sort::TitleAscending => Self::TitleAscending,
            Sort::TitleDescending => Self::TitleDescending,
            Sort::UpdatedNewest => Self::UpdatedNewest,
            Sort::UpdatedOldest => Self::UpdatedOldest,
            Sort::PublishedNewest => Self::PublishedNewest,
            Sort::PublishedOldest => Self::PublishedOldest,
        }
    }
}

/// What the list is asked for.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseQuery {
    /// The search text, as typed.
    pub search: String,
    /// The sort.
    pub sort: BrowseListSort,
}

impl From<&model::Query> for BrowseQuery {
    fn from(query: &model::Query) -> Self {
        Self {
            search: query.search.clone(),
            sort: query.sort.into(),
        }
    }
}

/// What kind of book it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseBookType {
    /// A Japanese comic.
    Manga,
    /// A Korean comic.
    Manhwa,
    /// A Chinese comic.
    Manhua,
    /// A text book.
    Book,
    /// Anything else.
    Other,
}

impl From<BookType> for BrowseBookType {
    fn from(kind: BookType) -> Self {
        match kind {
            BookType::Manga => Self::Manga,
            BookType::Manhwa => Self::Manhwa,
            BookType::Manhua => Self::Manhua,
            BookType::Book => Self::Book,
            BookType::Other => Self::Other,
        }
    }
}

/// A book of the list, with what a card shows.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseBook {
    /// The id.
    pub book_id: BookId,
    /// The title.
    pub title: String,
    /// Where the cover is, a path of the server or a URL, for the image resource of the cover.
    pub cover: Option<String>,
    /// The kind of book, when the server gave it.
    pub book_type: Option<BrowseBookType>,
    /// The year of publication, when the server gave it.
    pub publication_year: Option<u32>,
    /// How many chapters the book has, when the server gave it.
    pub total_chapters: Option<u32>,
}

impl From<&Book> for BrowseBook {
    fn from(book: &Book) -> Self {
        Self {
            book_id: book.book_id.clone(),
            title: book.title.clone(),
            cover: book.cover.clone(),
            book_type: book.book_type.map(BrowseBookType::from),
            publication_year: book.publication,
            total_chapters: book.total_chapters,
        }
    }
}

/// Why a page was not loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseFailure {
    /// The server cannot be reached and nothing on this device answers.
    Offline,
    /// The request failed with a shared code.
    Failed {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::Failure> for BrowseFailure {
    fn from(failure: model::Failure) -> Self {
        match failure {
            model::Failure::Offline => Self::Offline,
            model::Failure::Code(code) => Self::Failed { code },
        }
    }
}

/// Whether the list has a page after the last one loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseMore {
    /// Load more appends the next page.
    Available,
    /// The last page is loaded.
    Exhausted,
}

impl From<model::More> for BrowseMore {
    fn from(more: model::More) -> Self {
        match more {
            model::More::Available => Self::Available,
            model::More::Exhausted => Self::Exhausted,
        }
    }
}

/// Where the list is in loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BrowseLoad {
    /// The first page loads and no book is shown.
    Loading,
    /// The first page loads again and the books of the last answer stay.
    Refreshing,
    /// Nothing is loading.
    Ready {
        /// Whether a next page exists.
        more: BrowseMore,
    },
    /// The next page loads.
    LoadingMore,
    /// The next page failed: the books stay and Retry asks for it again.
    AppendFailed {
        /// Why.
        failure: BrowseFailure,
    },
    /// The first page failed.
    Failed {
        /// Why.
        failure: BrowseFailure,
    },
}

impl From<model::Load> for BrowseLoad {
    fn from(load: model::Load) -> Self {
        match load {
            model::Load::Loading => Self::Loading,
            model::Load::Refreshing => Self::Refreshing,
            model::Load::Ready(more) => Self::Ready { more: more.into() },
            model::Load::LoadingMore => Self::LoadingMore,
            model::Load::AppendFailed(failure) => Self::AppendFailed {
                failure: failure.into(),
            },
            model::Load::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
        }
    }
}

/// What the books list screen shows.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BrowseState {
    /// The query the list answers: it changes at once, before its books arrive.
    pub query: BrowseQuery,
    /// The books loaded so far, in order.
    pub books: Vec<BrowseBook>,
    /// How many books match.
    pub total: u32,
    /// Where the list is in loading.
    pub load: BrowseLoad,
}

impl From<&model::State> for BrowseState {
    fn from(state: &model::State) -> Self {
        Self {
            query: BrowseQuery::from(&state.query),
            books: state.books.iter().map(BrowseBook::from).collect(),
            total: state.total,
            load: state.load.into(),
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait BrowseStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: BrowseState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn BrowseStateListener>);

impl Listener for StateSink {
    type Value = BrowseState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it.
struct WatchingState {
    state: watch::Receiver<model::State>,
}

impl Watched for WatchingState {
    type Value = BrowseState;

    fn current(&self) -> BrowseState {
        BrowseState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<BrowseState> {
        self.state.changed().await.ok()?;
        Some(BrowseState::from(&*self.state.borrow_and_update()))
    }
}

/// The screen object of the books list. Kotlin gets it from [`Browse::open`] and finishes it when
/// the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct BrowseScreen {
    screen: gatuno_browse::application::Screen,
    gate: Gate,
}

#[uniffi::export]
impl BrowseScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<BrowseState, ErrorCode> {
        self.gate.enter()?;
        // Mapped from the borrow: a copy of every whole book first would be for nothing.
        Ok(BrowseState::from(&*self.screen.watch().borrow()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn BrowseStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Sets the search text: the list empties at once and page 1 of the search loads after a
    /// pause in typing. An answer to an older text never shows.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI hands a string over as an owned value"
    )]
    pub fn search(&self, text: String) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.search(&text);
        Ok(())
    }

    /// Sets the sort and loads page 1 again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn sort(&self, sort: BrowseListSort) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.sort(sort.into());
        Ok(())
    }

    /// Appends the next page, when the list is ready and has one.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn load_more(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.load_more();
        Ok(())
    }

    /// Loads page 1 again, keeping the books until it arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn refresh(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.refresh();
        Ok(())
    }

    /// Asks again for the page that failed.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Ends the watches and drops the request in flight; every later command does nothing. Not
    /// named `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn finish(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.close();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use gatuno_browse::domain::{Failure, Load, More, Query};
    use gatuno_core::ErrorCode;

    use super::{
        BrowseFailure, BrowseListSort, BrowseLoad, BrowseMore, BrowseQuery, BrowseState, Sort,
    };

    #[test]
    fn every_sort_maps_both_ways() {
        let across: Vec<Sort> = Sort::ALL
            .into_iter()
            .map(|sort| Sort::from(BrowseListSort::from(sort)))
            .collect();
        assert_eq!(across, Sort::ALL);
    }

    #[test]
    fn a_failure_keeps_its_code() {
        let load = Load::AppendFailed(Failure::Code(ErrorCode::ServerError));
        assert_eq!(
            BrowseLoad::from(load),
            BrowseLoad::AppendFailed {
                failure: BrowseFailure::Failed {
                    code: ErrorCode::ServerError
                }
            }
        );
        assert_eq!(
            BrowseLoad::from(Load::Ready(More::Exhausted)),
            BrowseLoad::Ready {
                more: BrowseMore::Exhausted
            }
        );
    }

    #[test]
    fn the_opening_state_is_loading_with_the_default_query() {
        let state = BrowseState::from(&gatuno_browse::domain::State::opening(Query::default()));
        assert_eq!(state.load, BrowseLoad::Loading);
        assert!(state.books.is_empty());
        assert_eq!(
            state.query,
            BrowseQuery {
                search: String::new(),
                sort: BrowseListSort::AddedNewest
            }
        );
    }
}
