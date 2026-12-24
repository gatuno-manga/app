//! What opening a chapter gives the screen: the state of the one session of an opened chapter,
//! and the typed failures of opening it and of asking for one of its pages. No message string
//! and no Boolean field: each answer is a variant.

use gatuno_content::{ChapterContent, ChapterKind, Manifest, PageImage, Unfinished};
use gatuno_core::{BookId, ChapterId, ErrorCode};

use crate::domain::Body;
use crate::domain::ports::TextParsing;

/// How a chapter is delivered, which picks the reader the screen shows (`READ-C1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentType {
    /// Page images.
    Image,
    /// Text.
    Text,
    /// A document file: PDF or EPUB.
    Document,
}

impl From<ChapterKind> for ContentType {
    fn from(kind: ChapterKind) -> Self {
        match kind {
            ChapterKind::Image => Self::Image,
            ChapterKind::Text => Self::Text,
            ChapterKind::Document => Self::Document,
        }
    }
}

/// Where the pages of an opened chapter come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// The downloaded copy on this device (`READ-O1`).
    Downloaded,
    /// The server, through the page cache.
    Online,
}

/// What is known of one page before its image is asked for: the width, the height and the
/// blurhash the api gave, when it gave them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageInfo {
    /// The position in the chapter, from 0.
    pub position: u32,
    /// The width in pixels.
    pub width: Option<u32>,
    /// The height in pixels.
    pub height: Option<u32>,
    /// The `BlurHash` placeholder.
    pub blur_hash: Option<String>,
}

impl PageInfo {
    /// The page at `position` of a manifest.
    #[must_use]
    pub fn of(position: u32, image: &PageImage) -> Self {
        let metadata = image.metadata.as_ref();
        Self {
            position,
            width: metadata.map(|each| each.width),
            height: metadata.map(|each| each.height),
            blur_hash: metadata.and_then(|each| each.blur_hash.clone()),
        }
    }
}

/// An opened chapter, as the screen draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The chapter.
    pub chapter_id: ChapterId,
    /// The book it belongs to.
    pub book_id: BookId,
    /// The title, when the server has one.
    pub title: Option<String>,
    /// Which reader to show.
    pub content_type: ContentType,
    /// Where its pages came from when the chapter opened. It is NOT live: a download that
    /// breaks later moves the session online without changing this, so the UI must not read it
    /// as where the pages come from now.
    pub source: Source,
    /// The pages of an image chapter, in reading order; none for the other types.
    pub pages: Vec<PageInfo>,
    /// The page to show first: the one the object was built with, held inside the chapter.
    pub start_page: u32,
    /// What the chapter holds besides pages: the parsed text of a text chapter, or the format
    /// of a document chapter, whose file is asked for apart (#753).
    pub body: Body,
}

impl Loaded {
    /// The chapter of `manifest`, to be read from `source`, starting at `page`. The text of a
    /// text chapter is parsed by `texts`.
    #[must_use]
    pub fn of(manifest: &Manifest, (source, page): (Source, u32), texts: &dyn TextParsing) -> Self {
        let pages = pages_of(&manifest.content);
        let last = u32::try_from(pages.len().saturating_sub(1)).unwrap_or(u32::MAX);
        Self {
            chapter_id: manifest.chapter.chapter_id.clone(),
            book_id: manifest.chapter.book_id.clone(),
            title: manifest.chapter.title.clone(),
            content_type: manifest.chapter.kind.into(),
            source,
            pages,
            start_page: page.min(last),
            body: Body::of(&manifest.content, texts),
        }
    }
}

/// The page infos of an image chapter, in order.
fn pages_of(content: &ChapterContent) -> Vec<PageInfo> {
    match content {
        ChapterContent::Images { pages } => pages
            .iter()
            .enumerate()
            .map(|(position, image)| {
                PageInfo::of(u32::try_from(position).unwrap_or(u32::MAX), image)
            })
            .collect(),
        ChapterContent::Document { .. }
        | ChapterContent::Text { .. }
        | ChapterContent::NotReady(_) => Vec::new(),
    }
}

/// A chapter the server has not finished (`READ-C4`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotReady {
    /// The server is still processing the chapter.
    Processing,
    /// Processing failed.
    Failed,
}

impl From<Unfinished> for NotReady {
    fn from(state: Unfinished) -> Self {
        match state {
            Unfinished::Processing => Self::Processing,
            Unfinished::Failed => Self::Failed,
        }
    }
}

/// Why a chapter did not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Failure {
    /// The server does not answer and nothing on this device can open the chapter: it is not
    /// downloaded, and the page cache is not read without the server (#331 decision 53). It is
    /// the input of the offline state of #581.
    Offline,
    /// Any other failure, as a shared code.
    Code(ErrorCode),
}

/// What the screen shows of the session, now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The chapter is being opened.
    Loading,
    /// The chapter is open.
    Loaded(Loaded),
    /// The server has not finished the chapter.
    NotReady(NotReady),
    /// The chapter did not open.
    Failed(Failure),
}

/// Why a page has no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageError {
    /// The chapter has no page at that position.
    OutOfRange,
    /// No chapter is open: it is loading, not an image chapter, or it failed.
    NotLoaded,
    /// The object closed while the page was asked for.
    Closed,
    /// The chapter changed (change chapter or retry) while the page was asked for: the answer
    /// belongs to a chapter that is no longer open, and the screen asks again for the new one.
    Superseded,
    /// The server does not answer, and the page is not downloaded.
    Offline,
    /// The image is over the maximum size.
    TooLarge,
    /// The response is not an image.
    NotAnImage,
    /// The page cannot be had: draw the placeholder.
    Miss,
    /// The page failed with a shared code.
    Code(ErrorCode),
}
