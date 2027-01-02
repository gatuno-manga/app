//! `UniFFI` bindings of the `gatuno-home` crate.
//!
//! The home screen (#441): [`Home::open`] builds a [`HomeScreen`], which takes no input, loads
//! at once and holds the four sections in one state with a stream and two commands. No record
//! has a Boolean field and no message string crosses: a section is hidden, shown or loading, an
//! error is a variant, and the books are the plain values a card needs. The ids are newtypes
//! (value classes in Kotlin, ADR 0002).
//!
//! What the screen reads from the state (the frames of #440):
//!
//! - a section is drawn only when `visibility` is `Shown`; `Loading` is the skeleton of the first
//!   load and `Hidden` draws nothing, header included (`HOME-C10`);
//! - a failed refresh of a section that has books is `Shown` with `error` set: the retry line
//!   (`HOME-G3`); one that failed with no book to keep is `Hidden` with `error` set;
//! - `retry` is `Running` on a section with an error while it is loaded again: the Loading state
//!   of the Retry of the section, and of the page when the section is one of the two lists;
//! - `status` says what the page as a whole is: `Empty` is the empty view, `OfflineNothingSaved`
//!   the offline view and `Failed` the error view, each with Retry (`HOME-C10`, `HOME-O2`);
//! - `featured` is the first 5 books of `latest_updates` and carries no error and no retry of its
//!   own: `latest_updates` says them, for they are one request;
//! - `latest_updates` and `recently_added` say their `sort`, for "View all".

use std::collections::HashMap;
use std::sync::Arc;

use gatuno_content::BookType;
use gatuno_core::{BookId, ErrorCode};
use gatuno_home::Screen;
use gatuno_home::domain::{self as model};
use gatuno_progress::Reading;
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::progress::CardReading;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `home` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Home {
    inner: gatuno_home::Home,
    gate: Gate,
}

impl Feature for Home {
    /// Over `content`, `progress`, the session, the client and the runtime its screens load on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_home::Wiring {
            content: over.domains.content.inner(),
            progress: over.domains.progress.inner(),
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_home::Home::build(wiring),
            gate,
        }
    }
}

impl Home {
    /// What the exports of the reading history (`latest_reads.rs`) are made of.
    pub(crate) const fn parts(&self) -> (&gatuno_home::Home, &Gate) {
        (&self.inner, &self.gate)
    }
}

#[uniffi::export]
impl Home {
    /// The screen of the home destination. It takes no input and loads on its own, so it returns
    /// at once with the loading state; the caller closes it when the screen leaves the back
    /// stack. A guest can open it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(&self) -> Result<Arc<HomeScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(HomeScreen {
            screen: Arc::new(self.inner.open()),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the home. Kotlin gets it from [`Home::open`] and closes it when the
/// screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct HomeScreen {
    screen: Arc<Screen>,
    gate: Gate,
}

#[uniffi::export]
impl HomeScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<HomeState, ErrorCode> {
        self.gate.enter()?;
        Ok(HomeState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn HomeStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Loads every section again, silently: the books shown stay until the new ones arrive. A
    /// load in flight that reads the server is joined.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn reload(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.reload();
        Ok(())
    }

    /// Loads again what failed: a section with an error, or the page that is offline or failed.
    /// What is loaded again says `Running` in `retry` until the load ends. The first request of the
    /// load is the probe of the server, so while it does not answer nothing else changes. The home also reloads on its own when the server answers again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Ends the loads and the watches of the screen; every later command does nothing. Not named
    /// `close`: that would collide with `close()` of the generated `Disposable` in Kotlin.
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

/// What a card of the home needs of a book.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HomeBook {
    /// The id.
    pub book_id: BookId,
    /// The title.
    pub title: String,
    /// The description, which the featured slide shows.
    pub description: Option<String>,
    /// The URL of the cover.
    pub cover: Option<String>,
    /// The kind of book.
    pub book_type: Option<HomeBookType>,
    /// How many chapters the book has.
    pub total_chapters: Option<u32>,
    /// What the card says of the reading; `None` for a book with no progress (`HOME-C21`).
    #[uniffi(default = None)]
    pub reading: Option<CardReading>,
}

/// The kind of a book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeBookType {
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

impl From<BookType> for HomeBookType {
    fn from(book_type: BookType) -> Self {
        match book_type {
            BookType::Manga => Self::Manga,
            BookType::Manhwa => Self::Manhwa,
            BookType::Manhua => Self::Manhua,
            BookType::Book => Self::Book,
            BookType::Other => Self::Other,
        }
    }
}

/// What the cards say of the reading.
type Readings = HashMap<BookId, Reading>;

impl HomeBook {
    fn over(book: &model::HomeBook, readings: &Readings) -> Self {
        Self {
            book_id: book.book_id.clone(),
            title: book.title.clone(),
            description: book.description.clone(),
            cover: book.cover.clone(),
            book_type: book.book_type.map(HomeBookType::from),
            total_chapters: book.total_chapters,
            reading: readings.get(&book.book_id).copied().map(CardReading::from),
        }
    }
}

/// The field a section is ordered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeSortField {
    /// When the server last changed the book.
    UpdatedAt,
    /// When the server first saw the book.
    CreatedAt,
}

/// The direction of a sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeSortDirection {
    /// Smallest first.
    Ascending,
    /// Largest first: the newest.
    Descending,
}

/// How a section is ordered: "View all" opens the books list sorted the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct HomeSort {
    /// The field.
    pub field: HomeSortField,
    /// The direction.
    pub direction: HomeSortDirection,
}

impl From<model::Sort> for HomeSort {
    fn from(sort: model::Sort) -> Self {
        let field = match sort.field {
            model::SortField::UpdatedAt => HomeSortField::UpdatedAt,
            model::SortField::CreatedAt => HomeSortField::CreatedAt,
        };
        let direction = match sort.direction {
            model::SortDirection::Ascending => HomeSortDirection::Ascending,
            model::SortDirection::Descending => HomeSortDirection::Descending,
        };
        Self { field, direction }
    }
}

/// What a section shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeVisibility {
    /// The first load has not ended: skeletons.
    Loading,
    /// It has books.
    Shown,
    /// It has no book and is not loading: nothing is drawn, header included.
    Hidden,
}

impl From<model::Visibility> for HomeVisibility {
    fn from(visibility: model::Visibility) -> Self {
        match visibility {
            model::Visibility::Loading => Self::Loading,
            model::Visibility::Shown => Self::Shown,
            model::Visibility::Hidden => Self::Hidden,
        }
    }
}

/// Why the last load of a section failed. The books it had are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeSectionError {
    /// The server does not answer and nothing is saved to answer from.
    Offline,
    /// Any other failure, with its shared code.
    Failed {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::SectionError> for HomeSectionError {
    fn from(error: model::SectionError) -> Self {
        match error {
            model::SectionError::Offline => Self::Offline,
            model::SectionError::Failed(code) => Self::Failed { code },
        }
    }
}

/// Whether the load that can clear the error of a section runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeRetry {
    /// No load runs, or the section has no error.
    Idle,
    /// The section says an error and is being loaded again: its Retry shows its Loading state.
    Running,
}

impl From<model::Retry> for HomeRetry {
    fn from(retry: model::Retry) -> Self {
        match retry {
            model::Retry::Idle => Self::Idle,
            model::Retry::Running => Self::Running,
        }
    }
}

/// One section of the home.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HomeSection {
    /// Whether it is loading, shown or hidden.
    pub visibility: HomeVisibility,
    /// The books, in order, each once: an id is the key of a book in the lists of the screen.
    pub books: Vec<HomeBook>,
    /// Why the last load failed, until a load ends well.
    pub error: Option<HomeSectionError>,
    /// Whether what failed is being loaded again.
    pub retry: HomeRetry,
    /// How the section is ordered, when it is a sort of the book list.
    pub sort: Option<HomeSort>,
}

impl HomeSection {
    fn over(section: &model::Section, readings: &Readings) -> Self {
        let books = section.books.iter();
        Self {
            visibility: section.visibility.into(),
            books: books.map(|book| HomeBook::over(book, readings)).collect(),
            error: section.error.map(HomeSectionError::from),
            retry: section.retry.into(),
            sort: section.sort.map(HomeSort::from),
        }
    }
}

/// What the page as a whole says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum HomeStatus {
    /// Latest updates or recently added has not ended its first load.
    Loading,
    /// There is something to show.
    Ready,
    /// The server answered and has no book, and the person has none to continue.
    Empty,
    /// The server does not answer and neither list has anything saved.
    OfflineNothingSaved,
    /// A list failed with nothing to keep, for a reason other than the server not answering.
    Failed {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::Status> for HomeStatus {
    fn from(status: model::Status) -> Self {
        match status {
            model::Status::Loading => Self::Loading,
            model::Status::Ready => Self::Ready,
            model::Status::Empty => Self::Empty,
            model::Status::OfflineNothingSaved => Self::OfflineNothingSaved,
            model::Status::Failed(code) => Self::Failed { code },
        }
    }
}

/// The state of the home screen.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct HomeState {
    /// The first 5 books of latest updates, for the carousel.
    pub featured: HomeSection,
    /// The 12 most recently updated books.
    pub latest_updates: HomeSection,
    /// The 12 most recently added books.
    pub recently_added: HomeSection,
    /// The books the signed-in user is reading; hidden for a guest.
    pub continue_reading: HomeSection,
    /// What the page says.
    pub status: HomeStatus,
}

impl From<&model::State> for HomeState {
    fn from(state: &model::State) -> Self {
        Self {
            featured: HomeSection::over(&state.featured, &state.readings),
            latest_updates: HomeSection::over(&state.latest_updates, &state.readings),
            recently_added: HomeSection::over(&state.recently_added, &state.readings),
            continue_reading: HomeSection::over(&state.continue_reading, &state.readings),
            status: state.status.into(),
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait HomeStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: HomeState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn HomeStateListener>);

impl Listener for StateSink {
    type Value = HomeState;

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
    type Value = HomeState;

    fn current(&self) -> HomeState {
        HomeState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<HomeState> {
        self.state.changed().await.ok()?;
        Some(HomeState::from(&*self.state.borrow_and_update()))
    }
}

#[cfg(test)]
#[path = "home_tests.rs"]
mod screen_tests;
