//! `UniFFI` bindings of the `gatuno-library` crate.
//!
//! The downloads page (#986), the Biblioteca tab of v1.0.0: [`LibraryShelf::open_downloads`] builds a
//! [`DownloadsPage`], which holds the page in one state with a stream and its commands. No message
//! string crosses: the counts, the sizes in bytes and the standing of each book are values, and the
//! screen says them.
//!
//! What the screen reads from the state (the frames of #985):
//!
//! - `Loaded` with no book is the empty view;
//! - a row changes only when its counts, its size or its standing do, so the files of a running
//!   chapter that end change `now` and the sizes alone;
//! - the rows come in the order to draw them in, which stays while sizes grow: the screen asks for
//!   [`DownloadsPage::arrange`] when the user comes back to it;
//! - an action that an `offers` count says 0 for is not offered;
//! - `removal` is what the question before a delete says. The delete itself asks nothing.

use std::sync::Arc;

use gatuno_core::{BookId, ErrorCode};
use gatuno_downloads::{ByteCount, Request};
use gatuno_library::Screen;
use gatuno_library::domain::{self as model, Standing};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::book_details::BookDetailsDownloadFailure;
use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `library` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`. Not named `Library`: the generated Kotlin uses a JNA
/// interface of that name.
#[derive(Debug, uniffi::Object)]
pub struct LibraryShelf {
    inner: gatuno_library::Library,
    gate: Gate,
}

impl Feature for LibraryShelf {
    /// Over `downloads`, `content`, the session, the client and the runtime its pages read on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_library::Wiring {
            downloads: over.domains.downloads.inner(),
            content: over.domains.content.inner(),
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_library::Library::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl LibraryShelf {
    /// The downloads page, sorted by `sort`. It returns at once with the loading state; the caller
    /// closes it when the screen leaves the back stack. A guest can open it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_downloads(&self, sort: DownloadsSort) -> Result<Arc<DownloadsPage>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(DownloadsPage {
            screen: self.inner.open_downloads(sort.into()),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the downloads page. Kotlin gets it from [`LibraryShelf::open_downloads`] and
/// closes it when the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct DownloadsPage {
    screen: Screen,
    gate: Gate,
}

#[uniffi::export]
impl DownloadsPage {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<DownloadsPageState, ErrorCode> {
        self.gate.enter()?;
        Ok(DownloadsPageState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn DownloadsPageListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Sorts the rows by `sort`.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_sort(&self, sort: DownloadsSort) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set_sort(sort.into());
        Ok(())
    }

    /// The user came back to the page: the rows are sorted again, and the free space is read again.
    /// While they look at it the rows keep their places.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn arrange(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.arrange();
        Ok(())
    }

    /// Reads the downloads again after they could not be.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Asks for `action` for the downloads of a book. It returns at once, and is carried out also
    /// when the page closes meanwhile.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn act_on_book(&self, book_id: BookId, action: DownloadsAction) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.act_on_book(book_id, action.into());
        Ok(())
    }

    /// Asks for `action` for every download of the user.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn act_on_all(&self, action: DownloadsAction) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.act_on_all(action.into());
        Ok(())
    }

    /// The page has told the notice.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn dismiss_notice(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.dismiss_notice();
        Ok(())
    }

    /// Ends the watches of the page; every later command does nothing. What was asked for before is
    /// carried out. Not named `close`: that would collide with `close()` of the generated
    /// `Disposable` in Kotlin.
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

/// How the books are sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsSort {
    /// What takes the most first.
    Largest,
    /// By title, from A to Z.
    Title,
    /// The book a chapter was queued for last first.
    Newest,
}

impl From<DownloadsSort> for model::Sort {
    fn from(sort: DownloadsSort) -> Self {
        match sort {
            DownloadsSort::Largest => Self::Largest,
            DownloadsSort::Title => Self::Title,
            DownloadsSort::Newest => Self::Newest,
        }
    }
}

/// What can be asked of the downloads of a book, or of all. A chapter the action does not fit is
/// left as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsAction {
    /// Stop what is queued or running.
    Pause,
    /// Queue what is paused.
    Resume,
    /// Queue what failed.
    Retry,
    /// Remove the downloads and their files.
    Delete,
}

impl From<DownloadsAction> for Request {
    fn from(action: DownloadsAction) -> Self {
        match action {
            DownloadsAction::Pause => Self::Pause,
            DownloadsAction::Resume => Self::Resume,
            DownloadsAction::Retry => Self::Retry,
            DownloadsAction::Delete => Self::Delete,
        }
    }
}

/// Where the chapters of a book stand: the one thing its row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsStanding {
    /// These many are being downloaded.
    Downloading {
        /// The chapters.
        chapters: u32,
    },
    /// These many wait for their turn.
    Queued {
        /// The chapters.
        chapters: u32,
    },
    /// These many wait for the unmetered network of their rule.
    WaitingForUnmeteredNetwork {
        /// The chapters.
        chapters: u32,
    },
    /// These many wait for the server.
    WaitingForConnection {
        /// The chapters.
        chapters: u32,
    },
    /// These many failed.
    Failed {
        /// The chapters.
        chapters: u32,
    },
    /// These many are paused.
    Paused {
        /// The chapters.
        chapters: u32,
    },
    /// Every one is done: there is nothing to say.
    Settled,
}

impl From<Standing> for DownloadsStanding {
    fn from(standing: Standing) -> Self {
        match standing {
            Standing::Downloading { chapters } => Self::Downloading { chapters },
            Standing::Queued { chapters } => Self::Queued { chapters },
            Standing::WaitingForUnmeteredNetwork { chapters: held } => by_network(held),
            Standing::WaitingForConnection { chapters } => Self::WaitingForConnection { chapters },
            Standing::Failed { chapters } => Self::Failed { chapters },
            Standing::Paused { chapters } => Self::Paused { chapters },
            Standing::Settled => Self::Settled,
        }
    }
}

const fn by_network(chapters: u32) -> DownloadsStanding {
    DownloadsStanding::WaitingForUnmeteredNetwork { chapters }
}

/// How many chapters each action does something to; 0 is an action that is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsOffers {
    /// Those Pause stops.
    pub pause: u32,
    /// Those Resume queues again.
    pub resume: u32,
    /// Those Try again queues again.
    pub retry: u32,
}

/// What a delete takes away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsRemoval {
    /// Books that leave the page.
    pub books: u32,
    /// Chapters with a download, in any state.
    pub chapters: u32,
    /// The bytes of their files.
    pub bytes: u64,
}

impl From<model::Removal> for DownloadsRemoval {
    fn from(removal: model::Removal) -> Self {
        Self {
            books: removal.books,
            chapters: removal.chapters,
            bytes: removal.size.get(),
        }
    }
}

/// A book with a download.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsBook {
    /// The book.
    pub book_id: BookId,
    /// Its title; none when this device has the book no more.
    pub title: Option<String>,
    /// The URL of its cover.
    pub cover: Option<String>,
    /// Chapters downloaded.
    pub done: u32,
    /// Chapters of the book, never fewer than those with a download; none when nobody said.
    pub total: Option<u32>,
    /// What its files take.
    pub bytes: u64,
    /// Where its chapters stand.
    pub standing: DownloadsStanding,
    /// The actions.
    pub offers: DownloadsOffers,
    /// What a delete takes away.
    pub removal: DownloadsRemoval,
}

impl From<&model::BookRow> for DownloadsBook {
    fn from(row: &model::BookRow) -> Self {
        let offers = row.offers;
        Self {
            book_id: row.book.clone(),
            title: row.title.clone(),
            cover: row.cover.clone(),
            done: row.done,
            total: row.total,
            bytes: row.size.get(),
            standing: row.standing.into(),
            offers: DownloadsOffers {
                pause: offers.pause,
                resume: offers.resume,
                retry: offers.retry,
            },
            removal: row.removal.into(),
        }
    }
}

/// Whether there is room for more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsRoom {
    /// There is, or the device does not say.
    Enough,
    /// Less than 1 GB is free: the page warns.
    Low,
}

/// A book of the bar of the space.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsPortion {
    /// The title, when it is known.
    pub title: Option<String>,
    /// What it takes.
    pub bytes: u64,
}

/// The books the bar does not name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsOthers {
    /// How many.
    pub books: u32,
    /// What they take.
    pub bytes: u64,
}

/// The space of the device, and what the downloads take of it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsSpace {
    /// The sum of the sizes of the books.
    pub used_bytes: u64,
    /// What is free; none when the device does not say.
    pub free_bytes: Option<u64>,
    /// Whether that is little.
    pub room: DownloadsRoom,
    /// The books that take the most, at most 3, the largest first.
    pub largest: Vec<DownloadsPortion>,
    /// The rest.
    pub others: Option<DownloadsOthers>,
}

impl From<&model::Space> for DownloadsSpace {
    fn from(space: &model::Space) -> Self {
        let portion = |each: &model::Portion| DownloadsPortion {
            title: each.title.clone(),
            bytes: each.size.get(),
        };
        Self {
            used_bytes: space.used.get(),
            free_bytes: space.free.map(ByteCount::get),
            room: match space.room {
                model::Room::Enough => DownloadsRoom::Enough,
                model::Room::Low => DownloadsRoom::Low,
            },
            largest: space.largest.iter().map(portion).collect(),
            others: space.others.map(|rest| DownloadsOthers {
                books: rest.books,
                bytes: rest.size.get(),
            }),
        }
    }
}

/// What the queue does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsPhase {
    /// Chapters are being downloaded: the action is Pause.
    Downloading,
    /// Chapters are ready and none runs yet: the action is Pause.
    Queued,
    /// Every one waits for the unmetered network of its rule: the action is Pause.
    WaitingForUnmeteredNetwork,
    /// Every one waits, one at least for the server: the action is Pause.
    WaitingForConnection,
    /// None is active and some are paused: the action is Resume.
    Paused,
}

impl From<model::Phase> for DownloadsPhase {
    fn from(phase: model::Phase) -> Self {
        match phase {
            model::Phase::Downloading => Self::Downloading,
            model::Phase::Queued => Self::Queued,
            model::Phase::WaitingForUnmeteredNetwork => Self::WaitingForUnmeteredNetwork,
            model::Phase::WaitingForConnection => Self::WaitingForConnection,
            model::Phase::Paused => Self::Paused,
        }
    }
}

/// What runs, waits or is paused, over every book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsNow {
    /// What the queue does.
    pub phase: DownloadsPhase,
    /// The chapters that do it.
    pub chapters: u32,
    /// The active chapters that are not running, while some run.
    pub behind: u32,
    /// The books of all these chapters.
    pub books: u32,
    /// Files finished of the running chapters.
    pub finished: u32,
    /// Files planned of them; 0 until one is planned.
    pub planned: u32,
}

impl From<model::Now> for DownloadsNow {
    fn from(now: model::Now) -> Self {
        Self {
            phase: now.phase.into(),
            chapters: now.chapters,
            behind: now.behind,
            books: now.books,
            finished: now.finished,
            planned: now.planned,
        }
    }
}

/// What failed, over every book.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsAttention {
    /// The chapters.
    pub chapters: u32,
    /// Their books.
    pub books: u32,
    /// The title of the book, when it is one and its title is known.
    pub title: Option<String>,
    /// Why they failed, when all did for one reason.
    pub reason: Option<BookDetailsDownloadFailure>,
}

impl From<&model::Attention> for DownloadsAttention {
    fn from(attention: &model::Attention) -> Self {
        Self {
            chapters: attention.chapters,
            books: attention.books,
            title: attention.title.clone(),
            reason: attention.reason.map(BookDetailsDownloadFailure::from),
        }
    }
}

/// What an action did not do, until it is dismissed or another action is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsNotice {
    /// These many chapters could not be changed; the others were.
    Incomplete {
        /// The chapters.
        chapters: u32,
    },
}

impl From<model::Notice> for DownloadsNotice {
    fn from(notice: model::Notice) -> Self {
        let model::Notice::Incomplete { chapters } = notice;
        Self::Incomplete { chapters }
    }
}

/// The page.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DownloadsContent {
    /// A mark of whose downloads they are, and no id: a question the user was asked about the
    /// downloads of one mark is not shown over those of another. The guest has one too.
    pub viewer: u64,
    /// The space.
    pub space: DownloadsSpace,
    /// What runs; none when nothing is active or paused.
    pub now: Option<DownloadsNow>,
    /// What failed; none when nothing did.
    pub attention: Option<DownloadsAttention>,
    /// The books, in the order to draw them in, each once: an id is the key of a row.
    pub books: Vec<DownloadsBook>,
    /// What a delete of everything takes away.
    pub removal: DownloadsRemoval,
    /// What the last action did not do.
    pub notice: Option<DownloadsNotice>,
}

impl From<&model::Page> for DownloadsContent {
    fn from(page: &model::Page) -> Self {
        Self {
            viewer: page.viewer.get(),
            space: DownloadsSpace::from(&page.space),
            now: page.now.map(DownloadsNow::from),
            attention: page.attention.as_ref().map(DownloadsAttention::from),
            books: page.books.iter().map(DownloadsBook::from).collect(),
            removal: page.removal.into(),
            notice: page.notice.map(DownloadsNotice::from),
        }
    }
}

/// The state of the downloads page.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum DownloadsPageState {
    /// The downloads of the user were not read yet.
    Loading,
    /// They could not be read: the error view, with Retry.
    Failed,
    /// The page; with no book it is the empty view.
    Loaded {
        /// What it shows.
        content: DownloadsContent,
    },
}

impl From<&model::State> for DownloadsPageState {
    fn from(state: &model::State) -> Self {
        match state {
            model::State::Loading => Self::Loading,
            model::State::Failed => Self::Failed,
            model::State::Loaded(page) => Self::Loaded {
                content: DownloadsContent::from(&**page),
            },
        }
    }
}

/// Who is told the state of the page. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait DownloadsPageListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: DownloadsPageState) -> Result<(), ListenerFailure>;
    /// The page is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn DownloadsPageListener>);

impl Listener for StateSink {
    type Value = DownloadsPageState;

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
    type Value = DownloadsPageState;

    fn current(&self) -> DownloadsPageState {
        DownloadsPageState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<DownloadsPageState> {
        self.state.changed().await.ok()?;
        Some(DownloadsPageState::from(&*self.state.borrow_and_update()))
    }
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
