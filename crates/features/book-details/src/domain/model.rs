//! What the book details screen shows.
//!
//! Nothing here is stored by the crate: each domain owns its data, and [`Details`] is the join
//! of them, rebuilt when any of them changes.

use gatuno_content::{
    Book, BookType, ChapterKind, ContentError, Named, Order, Origin, ScrapingStatus, Unfinished,
};
use gatuno_core::{BookId, ChapterId, ErrorCode};
use gatuno_downloads::{ByteCount, State as DownloadState};

use crate::domain::group::Group;
use crate::domain::language::LanguageOption;
use crate::domain::shelf::{Pick, Shelf, Tap};

/// Where a book or a list of chapters came from, so the screen can say it is offline data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The server answered.
    Server,
    /// The server did not, and the copy of this device did.
    Cache,
    /// The server said "too many requests", and the copy of this device answered (#973). It is
    /// saved data and the app is not offline.
    Limited,
}

impl Source {
    /// Whether it is the copy of this device.
    #[must_use]
    pub const fn is_saved(self) -> bool {
        match self {
            Self::Server => false,
            Self::Cache | Self::Limited => true,
        }
    }
}

/// The source of an answer of `content`.
#[must_use]
pub const fn source_of(origin: Origin) -> Source {
    match origin {
        Origin::Server => Source::Server,
        Origin::Cache => Source::Cache,
        Origin::Limited => Source::Limited,
    }
}

/// Why the screen has nothing to show, or a part of it failed. Never a message: the screen maps
/// each variant to a string of its own (`BOOK-G5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The server does not answer and nothing of the book is stored (`BOOK-O7`).
    Offline,
    /// The server does not know the book (`BOOK-R3`).
    NotFound,
    /// Any other failure, as a shared code. The code of a session that ended is one.
    Code(ErrorCode),
}

/// The failure a read of `content` ended in.
#[must_use]
pub const fn failure_of(error: ContentError) -> Failure {
    match error {
        ContentError::Offline => Failure::Offline,
        ContentError::Failed(ErrorCode::NotFound) => Failure::NotFound,
        ContentError::Failed(code) => Failure::Code(code),
    }
}

/// The book fields of `BOOK-C12`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookInfo {
    /// The book.
    pub book_id: BookId,
    /// The title.
    pub title: String,
    /// The description, when the server has one.
    pub description: Option<String>,
    /// The cover, as the server gives it; the image pipeline fetches it.
    pub cover: Option<String>,
    /// The authors. Empty for a book this device saw only in a list (`BOOK-O7`).
    pub authors: Vec<Named>,
    /// The tags. Empty for a book this device saw only in a list.
    pub tags: Vec<Named>,
    /// The names of the sensitive content the server gives the book, in alphabetical order and
    /// each once. Empty is none; `None` is not known, as the server or the copy of this device
    /// did not say.
    pub sensitive_content: Option<Vec<String>>,
    /// The type, when the server says it.
    pub book_type: Option<BookType>,
    /// The year of publication.
    pub publication_year: Option<u32>,
    /// The BCP 47 tag of the language the book was first written in, when the server says it.
    pub original_language: Option<String>,
    /// The chapter count the server states.
    pub chapter_count: Option<u32>,
    /// The chapters per language the server states (#1044); empty when it says none.
    pub per_language: Vec<(String, u32)>,
}

impl BookInfo {
    /// The fields of `book`.
    #[must_use]
    pub fn of(book: &Book) -> Self {
        let sensitive_content = book
            .relations
            .as_ref()
            .map(|known| sensitive_names(&known.sensitive_content));
        let relations = book.relations.clone().unwrap_or_default();
        Self {
            book_id: book.book_id.clone(),
            title: book.title.clone(),
            description: book.description.clone(),
            cover: book.cover.clone(),
            authors: relations.authors,
            tags: relations.tags,
            sensitive_content,
            book_type: book.book_type,
            publication_year: book.publication,
            original_language: book.original_language.clone(),
            chapter_count: book.total_chapters,
            per_language: book
                .list_progress
                .chapters_per_language
                .iter()
                .flatten()
                .map(|each| (each.language.clone(), each.count))
                .collect(),
        }
    }
}

/// `names` in one order, whatever gave them: the server sends them in none and the cache by name.
/// A class without a name has nothing to show.
fn sensitive_names(names: &[String]) -> Vec<String> {
    let mut shown: Vec<String> = names
        .iter()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect();
    shown.sort_by_cached_key(|name| (name.to_lowercase(), name.clone()));
    shown.dedup();
    shown
}

/// Whether a chapter can be opened (`BOOK-C15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Openable {
    /// It can.
    Ready,
    /// The server has not finished processing it, or failed to.
    NotReady(Unfinished),
}

impl Openable {
    /// The chapter's own status: a chapter with none is ready, as the list says nothing else.
    #[must_use]
    pub const fn of(status: Option<ScrapingStatus>) -> Self {
        match status {
            Some(ScrapingStatus::Processing) => Self::NotReady(Unfinished::Processing),
            Some(ScrapingStatus::Failed) => Self::NotReady(Unfinished::Failed),
            Some(ScrapingStatus::Ready) | None => Self::Ready,
        }
    }
}

/// What `progress` holds of a chapter, merged for its tile (`BOOK-C15`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    /// Nothing is kept.
    Unread,
    /// Opened, not far enough to count as read.
    Started {
        /// The page it was left at.
        page: u32,
    },
    /// Read: far enough, or marked, here or on the server.
    Read {
        /// The page it was left at.
        page: u32,
    },
    /// Read to the end.
    Completed {
        /// The page it was left at.
        page: u32,
    },
}

/// One chapter of the list with what the other domains say of it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapterRow {
    /// The chapter.
    pub chapter_id: ChapterId,
    /// The title, when the server has one.
    pub title: Option<String>,
    /// The index in the book; chapters can be numbered between two others.
    pub index: f64,
    /// The language of the chapter.
    pub language_code: String,
    /// How it is delivered.
    pub kind: ChapterKind,
    /// Whether it can be opened.
    pub openable: Openable,
    /// Read state, from `progress` and the read mark of the server.
    pub reading: Reading,
    /// The page to open it at: the saved one, or 0 for a finished chapter and for one with none.
    pub open_at: u32,
    /// The state of its download, from `downloads`; none when it has no record.
    pub download: Option<DownloadState>,
    /// The bytes of its files on this device; 0 when it has none.
    pub size: ByteCount,
    /// What a tap on its download indicator does; none when it has no indicator.
    pub tap: Option<Tap>,
    /// Where it stands in the selection.
    pub pick: Pick,
    /// Where it stands among the chapters of its number.
    pub group: Group,
}

/// The primary action of the screen (`BOOK-C13`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Primary {
    /// Nothing to open yet.
    Unavailable,
    /// Start reading at the first chapter of the book: the real first one, known from the
    /// server and not from the pages loaded in the order shown.
    Start {
        /// The chapter.
        chapter: ChapterId,
    },
    /// Every chapter was read: the last one was completed and has no next. Nothing to
    /// continue.
    Finished,
    /// Continue at the last read chapter and its saved page, or at the next one, where that was
    /// left, when the last is finished.
    Continue {
        /// The chapter.
        chapter: ChapterId,
        /// The page.
        page: u32,
    },
}

/// How many chapters of the book are read (`BOOK-C23`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadCount {
    /// The chapters read, never above `total`.
    pub read: u32,
    /// The chapters of the language being read, else of the book.
    pub total: u32,
}

/// Where the paging of the chapter list stands (`BOOK-C14`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paging {
    /// The first page is being fetched.
    Loading,
    /// The server has more chapters: load more.
    More,
    /// The next page is being fetched.
    LoadingMore,
    /// The server said the list is whole.
    End,
    /// The list is what this device saw, which can be a part of it: never shown as whole
    /// (`BOOK-O7`). Retry asks the server again.
    Cached,
    /// A page could not be fetched; Retry asks again.
    Failed(Failure),
}

/// The details of a book, loaded.
#[derive(Debug, Clone, PartialEq)]
pub struct Details {
    /// The book.
    pub book: BookInfo,
    /// Where the book came from.
    pub book_source: Source,
    /// The order of the chapter list.
    pub order: Order,
    /// The languages the filter offers; empty for a book in one language.
    pub languages: Vec<LanguageOption>,
    /// The one language the list, the counts and the downloads are of; none is every one.
    pub language: Option<String>,
    /// The language "N of M read" counts, to be named beside it; none when it is not named.
    pub read_language: Option<String>,
    /// The chapters loaded, in `order`.
    pub chapters: Vec<ChapterRow>,
    /// Where the chapters came from; none until a page arrived.
    pub chapters_source: Option<Source>,
    /// Where the paging stands.
    pub paging: Paging,
    /// The primary action.
    pub primary: Primary,
    /// The number of the chapter the button opens, when it is known (`BOOK-C22`).
    pub primary_number: Option<f64>,
    /// How many chapters are read; none when the number of chapters is not known.
    pub read: Option<ReadCount>,
    /// The downloads of the book, and what can be asked of them.
    pub shelf: Shelf,
}

/// The state of the screen.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// The book is being loaded.
    Loading,
    /// The book is loaded.
    Loaded(Box<Details>),
    /// There is no book to show.
    Failed(Failure),
}
