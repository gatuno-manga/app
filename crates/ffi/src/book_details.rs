//! `UniFFI` bindings of the `gatuno-book-details` crate (#449, #464): the object `Core` holds, which
//! builds the screen of a book details destination, and the screen's state, commands and typed
//! failures. No logic lives here: each record and enum maps one of the crate's types, and no
//! message string, no Boolean field and no path crosses.
//!
//! The record and enum names carry the prefix `BookDetails`, so none collides with the types of
//! another feature or with a Kotlin one (`List`, `Map`, `Result`, `Error`).

use std::sync::Arc;

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain as model;
use gatuno_content::{BookType, ChapterKind, Named, Order, Unfinished};
use gatuno_core::{BookId, ChapterId, ErrorCode, UserId};
use gatuno_downloads::{Failure, Queued, Request, State as DownloadState, Waiting};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::downloads::AutomaticDownload;
use crate::gate::Gate;
use crate::start::{Feature, Over};
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `book-details` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct BookDetails {
    inner: gatuno_book_details::BookDetails,
    gate: Gate,
}

impl Feature for BookDetails {
    /// Over the three domains the screen joins, the session whose scope a screen is opened in, the
    /// client, which says when the server answers again, and the runtime its screens load on.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let wiring = gatuno_book_details::Wiring {
            content: over.domains.content.inner(),
            downloads: over.domains.downloads.inner(),
            automatic: over.domains.downloads.automatic_downloads(),
            progress: over.domains.progress.inner(),
            session: over.capabilities.session.inner(),
            http: over.capabilities.http.inner(),
            runtime: Handle::current(),
        };
        Self {
            inner: gatuno_book_details::BookDetails::build(wiring),
            gate,
        }
    }
}

#[uniffi::export]
impl BookDetails {
    /// The screen of the destination of `book_id`. A guest can open it. It loads on its own and
    /// returns at once with the loading state; the caller closes it when the screen leaves the
    /// back stack, and builds a new one from the book id after the process was recreated.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(&self, book_id: BookId) -> Result<Arc<BookDetailsScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(BookDetailsScreen {
            screen: self.inner.open(book_id),
            gate: self.gate.clone(),
        }))
    }
}

/// The screen object of the book details. Kotlin gets it from [`BookDetails::open`] and
/// finishes it when the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct BookDetailsScreen {
    screen: Screen,
    gate: Gate,
}

#[uniffi::export]
impl BookDetailsScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<BookDetailsState, ErrorCode> {
        self.gate.enter()?;
        Ok(BookDetailsState::from(&self.screen.state()))
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn BookDetailsStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = WatchingState {
            state: self.screen.watch(),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// Appends the next page of chapters. It does nothing unless the state says there is more.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn load_more(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.load_more();
        Ok(())
    }

    /// Fetches the chapter list again from the start, in `order`.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_order(&self, order: BookDetailsOrder) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set_order(order.into());
        Ok(())
    }

    /// Loads the book again after a failure, or the chapters from the start after a failed page
    /// or an offline list.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn retry(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.retry();
        Ok(())
    }

    /// Asks for `action` for one chapter: the one its [`BookDetailsChapter::tap`] says, or one of
    /// its options. Asking the same twice does nothing the second time.
    ///
    /// This and the calls below return at once: the action is carried out by a task, also when
    /// the screen is finished meanwhile, and the state shows it. What could not be done is
    /// [`BookDetailsDownloads::notice`]. A delete asks nothing: the state says what it takes away,
    /// and the screen asks for the confirmation before the call.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn act_on_chapter(
        &self,
        chapter_id: ChapterId,
        action: BookDetailsAction,
    ) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.act_on_chapter(chapter_id, action.into());
        Ok(())
    }

    /// Asks for `action` for the chapters picked and leaves the selection mode. When it does
    /// nothing to any of them the selection stays.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn act_on_selection(&self, action: BookDetailsAction) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.act_on_selection(action.into());
        Ok(())
    }

    /// Asks for `action` for the whole book: the action of the summary strip, Download all (every
    /// ready chapter the server lists, loaded or not) or Delete all.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn act_on_book(&self, action: BookDetailsAction) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.act_on_book(action.into());
        Ok(())
    }

    /// Sets whether the book downloads its new chapters by itself. A guest cannot turn it on:
    /// the notice says so.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_automatic_download(&self, setting: AutomaticDownload) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set_automatic(setting.into());
        Ok(())
    }

    /// Starts to pick chapters, with `first` picked when there is one.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn start_selection(&self, first: Option<ChapterId>) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.start_selection(first);
        Ok(())
    }

    /// Picks a chapter, or no longer. It does nothing outside the selection mode.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "an exported method takes its arguments by value"
    )]
    pub fn toggle_selected(&self, chapter_id: ChapterId) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.toggle_selected(&chapter_id);
        Ok(())
    }

    /// Whose selection it is: the user of the session the screen was opened in, none for a
    /// guest. The host keeps it beside the chapters it saves for [`Self::restore_selection`].
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn selection_owner(&self) -> Result<Option<UserId>, ErrorCode> {
        self.gate.enter()?;
        Ok(self.screen.selection_owner())
    }

    /// Picks again the chapters the host saved before its process ended. It does nothing when
    /// `owner` is not the user of this screen.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "an exported method takes its arguments by value"
    )]
    pub fn restore_selection(
        &self,
        owner: Option<UserId>,
        chapters: Vec<ChapterId>,
    ) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.restore_selection(owner.as_ref(), chapters);
        Ok(())
    }

    /// Lists the chapters of `language` alone, or of every one with none, and keeps the choice
    /// for the book and the user on this device.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn set_language(&self, language: Option<String>) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.set_language(language);
        Ok(())
    }

    /// Picks every chapter that can be picked of the number of `chapter_id`, or none of them
    /// when all are picked.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "an exported method takes its arguments by value"
    )]
    pub fn toggle_group(&self, chapter_id: ChapterId) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.toggle_group(&chapter_id);
        Ok(())
    }

    /// Picks every chapter loaded now.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn select_all(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.select_all();
        Ok(())
    }

    /// Leaves the selection mode.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn clear_selection(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.clear_selection();
        Ok(())
    }

    /// The screen has shown the notice: it leaves the state, so that the same one can come again.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn dismiss_notice(&self) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.screen.dismiss_notice();
        Ok(())
    }

    /// Ends the watches of the screen; every later command does nothing, and the download actions
    /// asked for before are carried out. Not named `close`:
    /// that would collide with `close()` of the generated `Disposable` in Kotlin.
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

/// The order of the chapter list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsOrder {
    /// The lowest index first.
    Ascending,
    /// The highest index first.
    Descending,
}

impl From<BookDetailsOrder> for Order {
    fn from(order: BookDetailsOrder) -> Self {
        match order {
            BookDetailsOrder::Ascending => Self::Asc,
            BookDetailsOrder::Descending => Self::Desc,
        }
    }
}

impl From<Order> for BookDetailsOrder {
    fn from(order: Order) -> Self {
        match order {
            Order::Asc => Self::Ascending,
            Order::Desc => Self::Descending,
        }
    }
}

/// Where the book or the chapter list came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsSource {
    /// The server answered.
    Server,
    /// The server did not, and the copy of this device did.
    Cache,
    /// The server said "too many requests", and the copy of this device answered. Saved data,
    /// with the server there.
    Limited,
}

impl From<model::Source> for BookDetailsSource {
    fn from(source: model::Source) -> Self {
        match source {
            model::Source::Server => Self::Server,
            model::Source::Cache => Self::Cache,
            model::Source::Limited => Self::Limited,
        }
    }
}

/// Why there is nothing to show, or a page is missing. Never a message: the screen maps each
/// variant to a string of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsFailure {
    /// The server does not answer and nothing of the book is stored.
    Offline,
    /// The server does not know the book.
    NotFound,
    /// Any other failure, as a shared code. A session that ended is one.
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<model::Failure> for BookDetailsFailure {
    fn from(failure: model::Failure) -> Self {
        match failure {
            model::Failure::Offline => Self::Offline,
            model::Failure::NotFound => Self::NotFound,
            model::Failure::Code(code) => Self::Shared { code },
        }
    }
}

/// The type of a book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsBookType {
    /// A Japanese comic.
    Manga,
    /// A Korean comic.
    Manhwa,
    /// A Chinese comic.
    Manhua,
    /// A book.
    Book,
    /// Anything else.
    Other,
}

impl From<BookType> for BookDetailsBookType {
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

/// An author or a tag.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsLabel {
    /// The identifier on the server.
    pub identifier: String,
    /// The name.
    pub name: String,
}

impl From<&Named> for BookDetailsLabel {
    fn from(named: &Named) -> Self {
        Self {
            identifier: named.identifier.clone(),
            name: named.name.clone(),
        }
    }
}

/// The book fields of the header.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsBook {
    /// The book.
    pub book_id: BookId,
    /// The title.
    pub title: String,
    /// The description, when the server has one.
    pub description: Option<String>,
    /// The cover, as the server gives it; the image pipeline fetches it by book.
    pub cover: Option<String>,
    /// The authors; none for a book this device saw only in a list.
    pub authors: Vec<BookDetailsLabel>,
    /// The tags; none for a book this device saw only in a list.
    pub tags: Vec<BookDetailsLabel>,
    /// The names of its sensitive content, ordered; empty for none, absent when not known.
    pub sensitive_content: Option<Vec<String>>,
    /// The type, when the server says it.
    pub book_type: Option<BookDetailsBookType>,
    /// The year of publication.
    pub publication_year: Option<u32>,
    /// The BCP 47 tag of the language the book was first written in, when the server says it.
    pub original_language: Option<String>,
    /// The chapter count the server states.
    pub chapter_count: Option<u32>,
}

impl From<&model::BookInfo> for BookDetailsBook {
    fn from(book: &model::BookInfo) -> Self {
        Self {
            book_id: book.book_id.clone(),
            title: book.title.clone(),
            description: book.description.clone(),
            cover: book.cover.clone(),
            authors: book.authors.iter().map(BookDetailsLabel::from).collect(),
            tags: book.tags.iter().map(BookDetailsLabel::from).collect(),
            sensitive_content: book.sensitive_content.clone(),
            book_type: book.book_type.map(BookDetailsBookType::from),
            publication_year: book.publication_year,
            original_language: book.original_language.clone(),
            chapter_count: book.chapter_count,
        }
    }
}

/// How a chapter is delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsChapterKind {
    /// Page images.
    Image,
    /// A document file: PDF or EPUB.
    Document,
    /// Text.
    Text,
}

impl From<ChapterKind> for BookDetailsChapterKind {
    fn from(kind: ChapterKind) -> Self {
        match kind {
            ChapterKind::Image => Self::Image,
            ChapterKind::Document => Self::Document,
            ChapterKind::Text => Self::Text,
        }
    }
}

/// Whether a chapter can be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsOpenable {
    /// It can.
    Ready,
    /// The server is still processing it.
    Processing,
    /// The server failed to process it.
    ProcessingFailed,
}

impl From<model::Openable> for BookDetailsOpenable {
    fn from(openable: model::Openable) -> Self {
        match openable {
            model::Openable::Ready => Self::Ready,
            model::Openable::NotReady(Unfinished::Processing) => Self::Processing,
            model::Openable::NotReady(Unfinished::Failed) => Self::ProcessingFailed,
        }
    }
}

/// What progress holds of a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsReading {
    /// Nothing is kept.
    Unread,
    /// Opened, not far enough to count as read.
    Started,
    /// Read: far enough, or marked.
    Read,
    /// Read to the end.
    Completed,
}

impl From<model::Reading> for BookDetailsReading {
    fn from(reading: model::Reading) -> Self {
        match reading {
            model::Reading::Unread => Self::Unread,
            model::Reading::Started { .. } => Self::Started,
            model::Reading::Read { .. } => Self::Read,
            model::Reading::Completed { .. } => Self::Completed,
        }
    }
}

/// Why a download failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsDownloadFailure {
    /// The user must sign in again.
    SignInAgain,
    /// The device has no room.
    StorageFull,
    /// The chapter is not on the server.
    NotFound,
    /// The account may not open the chapter.
    NoAccess,
    /// The server did not answer in time.
    TimedOut,
    /// The server failed.
    Server,
    /// Any other cause.
    Unknown,
}

impl From<Failure> for BookDetailsDownloadFailure {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::SignInAgain => Self::SignInAgain,
            Failure::StorageFull => Self::StorageFull,
            Failure::NotFound => Self::NotFound,
            Failure::NoAccess => Self::NoAccess,
            Failure::TimedOut => Self::TimedOut,
            Failure::Server => Self::Server,
            Failure::Unknown => Self::Unknown,
        }
    }
}

/// The download state of a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsDownload {
    /// The chapter has no download.
    NotDownloaded,
    /// Queued and ready to run.
    Queued,
    /// Queued, held for the unmetered network.
    WaitingForUnmeteredNetwork,
    /// Queued, held for the connection.
    WaitingForConnection,
    /// Being transferred.
    Running {
        /// Files finished.
        finished: u32,
        /// Files planned; 0 until the chapter is planned.
        planned: u32,
    },
    /// Paused.
    Paused,
    /// Failed.
    Failed {
        /// Why.
        reason: BookDetailsDownloadFailure,
    },
    /// Downloaded.
    Done,
}

impl From<Option<DownloadState>> for BookDetailsDownload {
    fn from(state: Option<DownloadState>) -> Self {
        state.map_or(Self::NotDownloaded, Self::from)
    }
}

impl From<DownloadState> for BookDetailsDownload {
    fn from(state: DownloadState) -> Self {
        match state {
            DownloadState::Queued(queued) => held(queued),
            DownloadState::Running(progress) => Self::Running {
                finished: progress.finished(),
                planned: progress.planned(),
            },
            DownloadState::Paused => Self::Paused,
            DownloadState::Failed(failure) => Self::Failed {
                reason: failure.into(),
            },
            DownloadState::Done => Self::Done,
        }
    }
}

/// A queued chapter: ready, or held by a cause.
const fn held(queued: Queued) -> BookDetailsDownload {
    match queued {
        Queued::Ready => BookDetailsDownload::Queued,
        Queued::Waiting(Waiting::UnmeteredNetwork) => {
            BookDetailsDownload::WaitingForUnmeteredNetwork
        }
        Queued::Waiting(Waiting::Connection) => BookDetailsDownload::WaitingForConnection,
    }
}

/// What can be asked of the download of a chapter, of the chapters picked or of the whole book. A
/// chapter the action does not fit is left as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsAction {
    /// Queue what has no download.
    Download,
    /// Stop what is queued or running.
    Pause,
    /// Queue what is paused.
    Resume,
    /// Queue what failed.
    Retry,
    /// Remove the download and its files.
    Delete,
}

impl From<BookDetailsAction> for Request {
    fn from(action: BookDetailsAction) -> Self {
        match action {
            BookDetailsAction::Download => Self::Download,
            BookDetailsAction::Pause => Self::Pause,
            BookDetailsAction::Resume => Self::Resume,
            BookDetailsAction::Retry => Self::Retry,
            BookDetailsAction::Delete => Self::Delete,
        }
    }
}

impl From<Request> for BookDetailsAction {
    fn from(asked: Request) -> Self {
        match asked {
            Request::Download => Self::Download,
            Request::Pause => Self::Pause,
            Request::Resume => Self::Resume,
            Request::Retry => Self::Retry,
            Request::Delete => Self::Delete,
        }
    }
}

/// What a tap on the download indicator of a chapter does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsTap {
    /// It asks for the action ([`BookDetailsScreen::act_on_chapter`]).
    Ask {
        /// Download, Pause or Resume.
        action: BookDetailsAction,
    },
    /// It opens the options of a failed chapter: Try again and Delete.
    FailedOptions {
        /// Why it failed.
        reason: BookDetailsDownloadFailure,
    },
    /// It opens the options of a downloaded chapter: Delete.
    DoneOptions {
        /// The size of the chapter on this device.
        size_bytes: u64,
    },
}

impl From<model::Tap> for BookDetailsTap {
    fn from(tap: model::Tap) -> Self {
        match tap {
            model::Tap::Ask(asked) => Self::Ask {
                action: asked.into(),
            },
            model::Tap::FailedOptions(reason) => Self::FailedOptions {
                reason: reason.into(),
            },
            model::Tap::DoneOptions(size) => Self::DoneOptions {
                size_bytes: size.get(),
            },
        }
    }
}

/// Where a chapter stands in the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsPick {
    /// It cannot be picked: it is not ready and has no download.
    Unavailable,
    /// Not picked.
    Unpicked,
    /// Picked.
    Picked,
}

impl From<model::Pick> for BookDetailsPick {
    fn from(pick: model::Pick) -> Self {
        match pick {
            model::Pick::Unavailable => Self::Unavailable,
            model::Pick::Unpicked => Self::Unpicked,
            model::Pick::Picked => Self::Picked,
        }
    }
}

/// What a delete takes away, for the confirmation the screen asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsRemoval {
    /// Chapters with a download, in any state.
    pub chapters: u32,
    /// The size of their files.
    pub size_bytes: u64,
}

impl From<model::Removal> for BookDetailsRemoval {
    fn from(removal: model::Removal) -> Self {
        Self {
            chapters: removal.chapters,
            size_bytes: removal.size.get(),
        }
    }
}

/// The chapters picked, and how many of them each action fits: one that fits none is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsSelection {
    /// Chapters picked, of those loaded.
    pub chapters: u32,
    /// Those Download queues.
    pub to_download: u32,
    /// Those Pause stops.
    pub to_pause: u32,
    /// Those Resume queues.
    pub to_resume: u32,
    /// Those Retry queues.
    pub to_retry: u32,
    /// What Delete takes away; none when no picked chapter has a download.
    pub removal: Option<BookDetailsRemoval>,
}

impl From<model::Selected> for BookDetailsSelection {
    fn from(selected: model::Selected) -> Self {
        Self {
            chapters: selected.chapters,
            to_download: selected.download,
            to_pause: selected.pause,
            to_resume: selected.resume,
            to_retry: selected.retry,
            removal: selected.removal.map(BookDetailsRemoval::from),
        }
    }
}

/// What the downloads of the book are doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsPhase {
    /// Chapters are queued or being transferred.
    Downloading {
        /// How many, those held included.
        chapters: u32,
    },
    /// Every active chapter waits for the unmetered network its rule asks for.
    WaitingForUnmeteredNetwork {
        /// How many.
        chapters: u32,
    },
    /// Every active chapter waits, one at least for the connection.
    WaitingForConnection {
        /// How many.
        chapters: u32,
    },
    /// Nothing is active and some are paused.
    Paused {
        /// How many.
        chapters: u32,
    },
    /// Nothing is active or paused, and some failed.
    Failed {
        /// How many: the count of Try again.
        chapters: u32,
    },
    /// Every one is downloaded.
    Done,
}

impl From<model::Phase> for BookDetailsPhase {
    #[expect(
        clippy::excessive_nesting,
        reason = "the braces are of rustfmt, around a name that does not fit its line"
    )]
    fn from(phase: model::Phase) -> Self {
        match phase {
            model::Phase::Downloading { chapters } => Self::Downloading { chapters },
            model::Phase::WaitingForUnmeteredNetwork { chapters } => {
                Self::WaitingForUnmeteredNetwork { chapters }
            }
            model::Phase::WaitingForConnection { chapters } => {
                Self::WaitingForConnection { chapters }
            }
            model::Phase::Paused { chapters } => Self::Paused { chapters },
            model::Phase::Failed { chapters } => Self::Failed { chapters },
            model::Phase::Done => Self::Done,
        }
    }
}

/// The summary strip of the downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsStrip {
    /// Chapters downloaded.
    pub downloaded: u32,
    /// Chapters of the book, when the server said it.
    pub total: Option<u32>,
    /// The size of the chapters downloaded.
    pub size_bytes: u64,
    /// What the downloads are doing.
    pub phase: BookDetailsPhase,
    /// Files finished of the active chapters.
    pub files_finished: u32,
    /// Files planned of the active chapters; 0 until one is planned.
    pub files_planned: u32,
    /// The one action, for [`BookDetailsScreen::act_on_book`]; none when all are downloaded.
    pub action: Option<BookDetailsAction>,
}

impl From<model::Strip> for BookDetailsStrip {
    fn from(strip: model::Strip) -> Self {
        Self {
            downloaded: strip.done,
            total: strip.total,
            size_bytes: strip.size.get(),
            phase: strip.phase.into(),
            files_finished: strip.finished,
            files_planned: strip.planned,
            action: strip.action.map(BookDetailsAction::from),
        }
    }
}

/// Whether the whole book can be downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsDownloadAll {
    /// It can.
    Available,
    /// It was asked for and the chapter list is being read.
    Listing,
    /// Not now: it needs a connection to the server.
    NeedsServer,
}

impl From<model::DownloadAll> for BookDetailsDownloadAll {
    fn from(whole: model::DownloadAll) -> Self {
        match whole {
            model::DownloadAll::Available => Self::Available,
            model::DownloadAll::Listing => Self::Listing,
            model::DownloadAll::NeedsServer => Self::NeedsServer,
        }
    }
}

/// Why the last action did not do what was asked. The screen tells it once and calls
/// [`BookDetailsScreen::dismiss_notice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsNotice {
    /// The automatic download needs an account; nothing was turned on.
    SignInNeeded,
    /// The whole book needs the server; nothing was queued.
    ServerNeeded,
    /// Some chapters could not be changed; the others were.
    Incomplete {
        /// How many.
        chapters: u32,
    },
    /// The server listed fewer chapters than it says the book has: only those were queued.
    ListCutShort {
        /// The chapters listed.
        listed: u32,
        /// The chapters the server says there are.
        total: u32,
    },
    /// Nothing was done.
    Shared {
        /// The shared code.
        code: ErrorCode,
    },
}

impl From<model::Notice> for BookDetailsNotice {
    fn from(notice: model::Notice) -> Self {
        match notice {
            model::Notice::SignInNeeded => Self::SignInNeeded,
            model::Notice::ServerNeeded => Self::ServerNeeded,
            model::Notice::Incomplete { chapters } => Self::Incomplete { chapters },
            model::Notice::ListCutShort { listed, total } => Self::ListCutShort { listed, total },
            model::Notice::Failed(code) => Self::Shared { code },
        }
    }
}

/// The downloads of the book, and what can be asked of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsDownloads {
    /// The summary strip; none for a book with no download.
    pub strip: Option<BookDetailsStrip>,
    /// The selection; none outside the selection mode.
    pub selection: Option<BookDetailsSelection>,
    /// The option "Download all".
    pub download_all: BookDetailsDownloadAll,
    /// What the option "Delete all downloads" takes away; none when there is nothing.
    pub removal: Option<BookDetailsRemoval>,
    /// The option "Auto download new chapters".
    pub automatic: AutomaticDownload,
    /// What the last action could not do.
    pub notice: Option<BookDetailsNotice>,
}

impl From<&model::Shelf> for BookDetailsDownloads {
    fn from(shelf: &model::Shelf) -> Self {
        Self {
            strip: shelf.strip.map(BookDetailsStrip::from),
            selection: shelf.selected.map(BookDetailsSelection::from),
            download_all: shelf.download_all.into(),
            removal: shelf.removal.map(BookDetailsRemoval::from),
            automatic: shelf.automatic.into(),
            notice: shelf.notice.map(BookDetailsNotice::from),
        }
    }
}

/// One chapter of the list with what progress and downloads say of it.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BookDetailsChapter {
    /// The chapter.
    pub chapter_id: ChapterId,
    /// The title, when the server has one.
    pub title: Option<String>,
    /// The index in the book; a chapter can be numbered between two others.
    pub index: f64,
    /// The language of the chapter.
    pub language_code: String,
    /// How it is delivered.
    pub kind: BookDetailsChapterKind,
    /// Whether it can be opened.
    pub openable: BookDetailsOpenable,
    /// The read state.
    pub reading: BookDetailsReading,
    /// The page to open it at: the saved one, or 0 for a finished chapter and for one with none.
    pub open_at: u32,
    /// The state of its download.
    pub download: BookDetailsDownload,
    /// What a tap on its download indicator does; none when it has no indicator.
    pub tap: Option<BookDetailsTap>,
    /// Where it stands in the selection.
    pub pick: BookDetailsPick,
    /// Where it stands among the chapters of its number.
    pub group: BookDetailsGroup,
}

/// Where a group stands in the selection: the box of its heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsGroupPick {
    /// No chapter of it can be picked.
    Unavailable,
    /// None is picked.
    Unpicked,
    /// Some are.
    Mixed,
    /// All are.
    Picked,
}

impl From<model::GroupPick> for BookDetailsGroupPick {
    fn from(pick: model::GroupPick) -> Self {
        match pick {
            model::GroupPick::Unavailable => Self::Unavailable,
            model::GroupPick::Unpicked => Self::Unpicked,
            model::GroupPick::Mixed => Self::Mixed,
            model::GroupPick::Picked => Self::Picked,
        }
    }
}

/// Where a row stands among the chapters of its number, which follow each other in the list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsGroup {
    /// The number is in one language.
    Single,
    /// The first row of a group, which the heading goes over.
    Head {
        /// The languages of the group.
        languages: Vec<String>,
        /// The box of the heading.
        pick: BookDetailsGroupPick,
    },
    /// One more row of the group.
    Member,
}

impl From<&model::Group> for BookDetailsGroup {
    fn from(group: &model::Group) -> Self {
        match group {
            model::Group::Single => Self::Single,
            model::Group::Head { languages, pick } => Self::Head {
                languages: languages.clone(),
                pick: (*pick).into(),
            },
            model::Group::Member => Self::Member,
        }
    }
}

/// One language the filter offers.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsLanguage {
    /// The language, as the server names it.
    pub code: String,
    /// Its chapters, when the server counts them.
    pub chapters: Option<u32>,
}

impl From<&model::LanguageOption> for BookDetailsLanguage {
    fn from(option: &model::LanguageOption) -> Self {
        Self {
            code: option.code.clone(),
            chapters: option.chapters,
        }
    }
}

impl From<&model::ChapterRow> for BookDetailsChapter {
    fn from(row: &model::ChapterRow) -> Self {
        Self {
            chapter_id: row.chapter_id.clone(),
            title: row.title.clone(),
            index: row.index,
            language_code: row.language_code.clone(),
            kind: row.kind.into(),
            openable: row.openable.into(),
            reading: row.reading.into(),
            open_at: row.open_at,
            download: row.download.into(),
            tap: row.tap.map(BookDetailsTap::from),
            pick: row.pick.into(),
            group: (&row.group).into(),
        }
    }
}

/// The primary action of the screen.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsPrimary {
    /// Nothing to open yet.
    Unavailable,
    /// Start reading at the first chapter of the book.
    Start {
        /// The chapter.
        chapter_id: ChapterId,
    },
    /// Every chapter was read; there is nothing to continue.
    Finished,
    /// Continue at the last read chapter and its page, or at the next one, where that was left,
    /// when the last is finished.
    Continue {
        /// The chapter.
        chapter_id: ChapterId,
        /// The page.
        page: u32,
    },
}

impl From<&model::Primary> for BookDetailsPrimary {
    fn from(primary: &model::Primary) -> Self {
        match primary {
            model::Primary::Unavailable => Self::Unavailable,
            model::Primary::Finished => Self::Finished,
            model::Primary::Start { chapter } => Self::Start {
                chapter_id: chapter.clone(),
            },
            model::Primary::Continue { chapter, page } => Self::Continue {
                chapter_id: chapter.clone(),
                page: *page,
            },
        }
    }
}

/// How many chapters of the book are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct BookDetailsReadCount {
    /// The chapters read, never above `total`.
    pub read: u32,
    /// The chapters there are.
    pub total: u32,
}

impl From<model::ReadCount> for BookDetailsReadCount {
    fn from(count: model::ReadCount) -> Self {
        Self {
            read: count.read,
            total: count.total,
        }
    }
}

/// Where the paging of the chapter list stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDetailsPaging {
    /// The first page is being fetched.
    Loading,
    /// The server has more: load more.
    More,
    /// The next page is being fetched.
    LoadingMore,
    /// The server said the list is whole.
    End,
    /// The list is what this device saw, which can be a part of it: never shown as whole.
    Cached,
    /// A page could not be fetched; Retry asks again.
    Failed {
        /// Why.
        failure: BookDetailsFailure,
    },
}

impl From<model::Paging> for BookDetailsPaging {
    fn from(paging: model::Paging) -> Self {
        match paging {
            model::Paging::Loading => Self::Loading,
            model::Paging::More => Self::More,
            model::Paging::LoadingMore => Self::LoadingMore,
            model::Paging::End => Self::End,
            model::Paging::Cached => Self::Cached,
            model::Paging::Failed(failure) => Self::Failed {
                failure: failure.into(),
            },
        }
    }
}

/// The book, loaded.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct BookDetailsContent {
    /// The header fields.
    pub book: BookDetailsBook,
    /// Where the book came from.
    pub book_source: BookDetailsSource,
    /// The order of the chapter list.
    pub order: BookDetailsOrder,
    /// The languages the filter offers; empty for a book in one language.
    pub languages: Vec<BookDetailsLanguage>,
    /// The one language listed; none is every language.
    pub language: Option<String>,
    /// The language `read` counts, to be named beside it; none when it is not named.
    pub read_language: Option<String>,
    /// The chapters loaded, in that order.
    pub chapters: Vec<BookDetailsChapter>,
    /// Where the chapters came from; none until a page arrived.
    pub chapters_source: Option<BookDetailsSource>,
    /// Where the paging stands.
    pub paging: BookDetailsPaging,
    /// The primary action.
    pub primary: BookDetailsPrimary,
    /// The number of the chapter a start or continue action opens, when it is known.
    pub primary_number: Option<f64>,
    /// How many chapters are read; none when the number of chapters is not known.
    pub read: Option<BookDetailsReadCount>,
    /// The downloads of the book.
    pub downloads: BookDetailsDownloads,
}

impl From<&model::Details> for BookDetailsContent {
    fn from(details: &model::Details) -> Self {
        Self {
            book: (&details.book).into(),
            book_source: details.book_source.into(),
            order: details.order.into(),
            languages: details
                .languages
                .iter()
                .map(BookDetailsLanguage::from)
                .collect(),
            language: details.language.clone(),
            read_language: details.read_language.clone(),
            chapters: details
                .chapters
                .iter()
                .map(BookDetailsChapter::from)
                .collect(),
            chapters_source: details.chapters_source.map(BookDetailsSource::from),
            paging: details.paging.into(),
            primary: (&details.primary).into(),
            primary_number: details.primary_number,
            read: details.read.map(BookDetailsReadCount::from),
            downloads: (&details.shelf).into(),
        }
    }
}

/// What the book details screen shows.
#[expect(
    clippy::large_enum_variant,
    reason = "the state crosses the FFI by value, once per change; a UniFFI enum field cannot be boxed"
)]
#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum BookDetailsState {
    /// The book is being loaded.
    Loading,
    /// The book is loaded.
    Loaded {
        /// What it holds.
        content: BookDetailsContent,
    },
    /// There is no book to show; Retry asks again, except after the end of the session.
    Failed {
        /// Why.
        failure: BookDetailsFailure,
    },
}

impl From<&model::State> for BookDetailsState {
    fn from(state: &model::State) -> Self {
        match state {
            model::State::Loading => Self::Loading,
            model::State::Loaded(details) => Self::Loaded {
                content: BookDetailsContent::from(&**details),
            },
            model::State::Failed(failure) => Self::Failed {
                failure: (*failure).into(),
            },
        }
    }
}

/// Who is told the state of the screen. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait BookDetailsStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: BookDetailsState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn BookDetailsStateListener>);

impl Listener for StateSink {
    type Value = BookDetailsState;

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
    type Value = BookDetailsState;

    fn current(&self) -> BookDetailsState {
        BookDetailsState::from(&*self.state.borrow())
    }

    async fn changed(&mut self) -> Option<BookDetailsState> {
        self.state.changed().await.ok()?;
        Some(BookDetailsState::from(&*self.state.borrow_and_update()))
    }
}

#[cfg(test)]
#[path = "book_details_tests.rs"]
mod screen_tests;
