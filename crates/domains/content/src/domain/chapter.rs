//! A chapter, a page of a book's chapter list, and the manifest of what a chapter holds.
//!
//! `completed` and the last page belong to the `progress` crate, not here. What the server says of
//! the read mark is here ([`ServerRead`]), because it comes with the chapter list; the marks made on
//! this device are in `progress`, and the book page joins the two.

use gatuno_core::{BookId, ChapterId};

use crate::domain::book::CoverMetadata;
use crate::domain::query::Order;
use crate::domain::scan_group::ScanGroup;

/// What the server says about an image: the size in bytes is what `downloads` checks a stored
/// file against.
pub type ImageMetadata = CoverMetadata;

/// How a chapter's content is delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChapterKind {
    /// Page images (manga, manhwa, manhua).
    Image,
    /// A document file: PDF or EPUB.
    Document,
    /// Text: Markdown, HTML or plain.
    Text,
}

impl ChapterKind {
    /// The name the API uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Document => "document",
            Self::Text => "text",
        }
    }

    /// The kind of a name the API sent. `None` for a name this crate does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Image, Self::Document, Self::Text]
            .into_iter()
            .find(|each| each.name().eq_ignore_ascii_case(name))
    }
}

/// The scraping status the server keeps on a chapter. A chapter with no status counts as ready,
/// as in v0.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrapingStatus {
    /// The server is still processing the chapter.
    Processing,
    /// The chapter can be opened.
    Ready,
    /// Processing failed.
    Failed,
}

impl ScrapingStatus {
    /// The name the API uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Processing => "process",
            Self::Ready => "ready",
            Self::Failed => "error",
        }
    }

    /// The status of a name the API sent. `None` for a name this crate does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Processing, Self::Ready, Self::Failed]
            .into_iter()
            .find(|each| each.name().eq_ignore_ascii_case(name))
    }
}

/// Whether the user marked a chapter read, as the chapter list of the server said last
/// (`BOOK-C25`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ServerRead {
    /// No list said it to this user: a guest, a chapter seen only by itself, or a list that left
    /// it out. It does not say that the chapter is unread.
    #[default]
    Unknown,
    /// Not marked.
    Unread,
    /// Marked, on this device or on another.
    Read,
}

impl ServerRead {
    /// The state of the optional value of the API, and of the stored column.
    #[must_use]
    pub const fn of(read: Option<bool>) -> Self {
        match read {
            None => Self::Unknown,
            Some(false) => Self::Unread,
            Some(true) => Self::Read,
        }
    }

    /// The value to store; `None` when it is not known.
    #[must_use]
    pub const fn known(self) -> Option<bool> {
        match self {
            Self::Unknown => None,
            Self::Unread => Some(false),
            Self::Read => Some(true),
        }
    }
}

/// The two states of a chapter the server has not finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unfinished {
    /// The server is still processing the chapter.
    Processing,
    /// Processing failed.
    Failed,
}

/// The format of a document chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentFormat {
    /// A PDF file.
    Pdf,
    /// An EPUB file.
    Epub,
}

impl DocumentFormat {
    /// The name the API uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pdf => "pdf",
            Self::Epub => "epub",
        }
    }

    /// The format of a name the API sent. `None` for a name this crate does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Pdf, Self::Epub]
            .into_iter()
            .find(|each| each.name().eq_ignore_ascii_case(name))
    }
}

/// The format of a text chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextFormat {
    /// Markdown.
    Markdown,
    /// HTML.
    Html,
    /// Plain text.
    Plain,
}

impl TextFormat {
    /// The name the API uses.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Html => "html",
            Self::Plain => "plain",
        }
    }

    /// The format of a name the API sent. `None` for a name this crate does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Markdown, Self::Html, Self::Plain]
            .into_iter()
            .find(|each| each.name().eq_ignore_ascii_case(name))
    }
}

/// The previous and the next chapter of a chapter, in its language, as the server gave them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Neighbours {
    /// The chapter before this one; `None` for the first.
    pub previous: Option<ChapterId>,
    /// The chapter after this one; `None` for the last.
    pub next: Option<ChapterId>,
}

/// A chapter, as the chapter list and the chapter itself describe it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    /// The id.
    pub chapter_id: ChapterId,
    /// The book it belongs to.
    pub book_id: BookId,
    /// The title; the server may have none.
    pub title: Option<String>,
    /// The position in the book. It can have a fraction.
    pub index: f64,
    /// The language of the chapter.
    pub language_code: String,
    /// How its content is delivered.
    pub kind: ChapterKind,
    /// Whether it can be opened; `None` counts as ready. It is the scraping status of the server,
    /// except that a chapter whose content is known is ready while the server scrapes it again
    /// (see [`Chapter::with_content`]).
    pub status: Option<ScrapingStatus>,
    /// The neighbours; `None` until a response of the chapter itself gave them, because a list
    /// item has none and an unknown neighbour is not the end of the book.
    pub neighbours: Option<Neighbours>,
    /// Whether the server has it marked read for this user, as its list said last.
    pub server_read: ServerRead,
}

impl Chapter {
    /// The chapter, when its content is in the answer or stored on this device. The server sets
    /// the status back to `process`, and to `error` when that fails, each time it scrapes a
    /// chapter again, and keeps what it has until the new content is there. So such a chapter is
    /// ready.
    #[must_use]
    pub fn with_content(self) -> Self {
        let status = self.status.map(|_| ScrapingStatus::Ready);
        Self { status, ..self }
    }

    /// Whether the status says there is nothing to open.
    #[must_use]
    pub const fn is_unfinished(&self) -> bool {
        matches!(
            self.status,
            Some(ScrapingStatus::Processing | ScrapingStatus::Failed)
        )
    }
}

/// One page image of an image chapter.
#[derive(Debug, Clone, PartialEq)]
pub struct PageImage {
    /// The position of the page in the chapter.
    pub index: u32,
    /// The URL of the image.
    pub url: String,
    /// What the server says about the image, with the size in bytes when it gives one.
    pub metadata: Option<ImageMetadata>,
}

/// What a chapter holds.
#[derive(Debug, Clone, PartialEq)]
pub enum ChapterContent {
    /// Page images, in reading order.
    Images {
        /// The pages.
        pages: Vec<PageImage>,
    },
    /// A document file.
    Document {
        /// PDF or EPUB.
        format: DocumentFormat,
        /// The URL of the file.
        url: String,
        /// The size in bytes when the api gives it; the v0.4.1 api does not.
        size_bytes: Option<u64>,
    },
    /// Text.
    Text {
        /// Markdown, HTML or plain.
        format: TextFormat,
        /// The text.
        content: String,
    },
    /// The server has not finished the chapter and has no content of it: there is nothing to
    /// open yet.
    NotReady(Unfinished),
}

impl ChapterContent {
    /// Whether there is something to open: at least one page, the address of a document, or a
    /// text.
    #[must_use]
    pub const fn has_some(&self) -> bool {
        match self {
            Self::Images { pages } => !pages.is_empty(),
            Self::Document { url, .. } => !url.is_empty(),
            Self::Text { content, .. } => !content.is_empty(),
            Self::NotReady(_) => false,
        }
    }
}

/// A chapter and what it holds: the value `downloads` and the readers work from.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// The chapter, with its neighbours.
    pub chapter: Chapter,
    /// What it holds.
    pub content: ChapterContent,
    /// The groups it is credited to, in the order of the server; none when it names none.
    pub scan_groups: Vec<ScanGroup>,
}

/// The default size of a chapter list page, the server's own.
pub const CHAPTER_PAGE_LIMIT: u32 = 200;

/// A page of a book's chapter list, by cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterQuery {
    /// The book.
    pub book: BookId,
    /// The cursor of the page, as the server gave it; `None` for the first page.
    pub cursor: Option<String>,
    /// The page size, from 1 to 500.
    pub limit: u32,
    /// Ascending or descending by index.
    pub order: Order,
    /// Only the chapters of this language; `None` for every language.
    pub language_code: Option<String>,
}

impl ChapterQuery {
    /// The first page of a book, ascending, in every language.
    #[must_use]
    pub const fn new(book: BookId) -> Self {
        Self {
            book,
            cursor: None,
            limit: CHAPTER_PAGE_LIMIT,
            order: Order::Asc,
            language_code: None,
        }
    }
}

/// One page of a book's chapter list.
#[derive(Debug, Clone, PartialEq)]
pub struct ChapterPage {
    /// The chapters of the page, in the order asked for.
    pub chapters: Vec<Chapter>,
    /// The cursor of the next page; `None` after the last, so it also says whether one follows.
    /// Offline it is the end of the cached list, which can be a part of the book's.
    pub next_cursor: Option<String>,
    /// The languages the book has chapters in.
    pub available_languages: Vec<String>,
}
