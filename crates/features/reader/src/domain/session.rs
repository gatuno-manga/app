//! What opening a chapter gives the screen: the state of the one session of an opened chapter,
//! and the typed failures of opening it and of asking for one of its pages. No message string
//! and no Boolean field: each answer is a variant.

use gatuno_content::{ChapterContent, ChapterKind, Manifest, PageImage, Unfinished};
use gatuno_core::{BookId, ChapterId, ErrorCode};
use gatuno_progress::ChapterProgress;

use crate::domain::offline::{Links, Neighbour, Neighbours, Offline};
use crate::domain::ports::TextParsing;
use crate::domain::{Body, LinkTarget, link_target};

/// Where a chapter is opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartAt {
    /// At the page the destination gave.
    Given(u32),
    /// Where the user left it: what `progress` has of it, when it has anything.
    Kept(Option<ChapterProgress>),
}

impl StartAt {
    /// The page to start at in a chapter of `pages` pages, inside the chapter.
    fn page_in(&self, kind: ChapterKind, pages: u32) -> u32 {
        let page = match self {
            Self::Given(page) => *page,
            Self::Kept(kept) => kept
                .as_ref()
                .map_or(0, |row| row.resume_page_in(kind, pages)),
        };
        page.min(pages.saturating_sub(1))
    }
}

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

/// The names of a chapter that are not its title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Names {
    /// The title of the book, when this device has it saved.
    pub book_title: Option<String>,
    /// The position of the chapter in the book as text, such as `10` or `10.5`: a screen names a
    /// chapter with no title by it.
    pub number: String,
    /// What this device has saved of the next chapter, for the panel at the end (#1038); `None`
    /// when it has no row of it.
    pub next: Option<ChapterName>,
}

/// The names of another chapter, from the saved chapter list of the book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterName {
    /// The chapter the names are of.
    pub chapter_id: ChapterId,
    /// Its title, when the server has one.
    pub title: Option<String>,
    /// Its position in the book as text.
    pub number: String,
}

/// A group the chapter is credited to (`READ-C32`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanGroup {
    /// Its name: never empty, at most 100 characters.
    pub name: String,
    /// Its page, when it has one the app may open.
    pub link: Option<LinkTarget>,
}

impl From<&gatuno_content::ScanGroup> for ScanGroup {
    fn from(group: &gatuno_content::ScanGroup) -> Self {
        Self {
            name: group.name().to_owned(),
            link: group.link().and_then(link_target),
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
    /// What the top bar names besides the title (`READ-C10`). Boxed, so that the state of a
    /// screen with no chapter stays small.
    pub names: Box<Names>,
    /// Which reader to show.
    pub content_type: ContentType,
    /// Where its pages come from now. It is live: a download that breaks moves the session
    /// online and the state changes with it.
    pub source: Source,
    /// The pages in reading order: those of an image chapter, and those of a text chapter that
    /// is drawn, which have a position and nothing else (they are no images). None for a
    /// document and for a text over the limit of the parser. So the number of pages and the page
    /// the reader is on mean the same for both types.
    pub pages: Vec<PageInfo>,
    /// The page to show first: the one the object was built with, or where the chapter was left
    /// when it was built with none. It is inside the chapter. The page of a text chapter is one
    /// of its [`TextPosition`](crate::domain::TextPosition), whose place is in the body.
    pub start_page: u32,
    /// What the chapter holds besides pages: the parsed text of a text chapter, or the format
    /// of a document chapter, whose file is asked for apart (#753).
    pub body: Body,
    /// The previous and the next chapter, with whether each can be opened now (`READ-O5`).
    /// Live: they change when the server stops or starts answering, when a neighbour is
    /// downloaded or removed, and (`READ-C28`) when a downloaded chapter that opened has its
    /// links refreshed from the server.
    pub neighbours: Neighbours,
    /// The groups it is credited to, in the order of the server, for the panel after its end.
    pub scan_groups: Vec<ScanGroup>,
}

impl Loaded {
    /// Shows the chapter at `page`, which is inside it: the page to show first, and for a text
    /// chapter its place.
    pub fn show_at(&mut self, page: u32) {
        self.start_page = page;
        start_at(&mut self.body, page);
    }

    /// The chapter of `manifest`, to be read from `source`, opened as `opening` says. The
    /// text of a text chapter is parsed by `texts`.
    #[must_use]
    pub fn of(
        manifest: &Manifest,
        (source, opening): (Source, &StartAt),
        texts: &dyn TextParsing,
    ) -> Self {
        let mut body = Body::of(&manifest.content, texts);
        let pages = match &body {
            Body::Text(text) if text.document.is_ok() => text_pages(text.position.pages()),
            Body::Text(_) | Body::Pages | Body::Document { .. } => pages_of(&manifest.content),
        };
        let count = u32::try_from(pages.len()).unwrap_or(u32::MAX);
        let start_page = opening.page_in(manifest.chapter.kind, count);
        start_at(&mut body, start_page);
        Self {
            chapter_id: manifest.chapter.chapter_id.clone(),
            book_id: manifest.chapter.book_id.clone(),
            title: manifest.chapter.title.clone(),
            names: Box::new(Names {
                book_title: None,
                number: manifest.chapter.index.to_string(),
                next: None,
            }),
            content_type: manifest.chapter.kind.into(),
            source,
            pages,
            start_page,
            body,
            neighbours: assumed(&Links::of(manifest)),
            scan_groups: manifest.scan_groups.iter().map(ScanGroup::from).collect(),
        }
    }
}

/// The pages of a text chapter: positions only.
fn text_pages(count: u32) -> Vec<PageInfo> {
    let page = |position| PageInfo {
        position,
        width: None,
        height: None,
        blur_hash: None,
    };
    (0..count).map(page).collect()
}

/// Puts the place of `page` in the body of a text chapter.
fn start_at(body: &mut Body, page: u32) {
    if let Body::Text(text) = body {
        text.start = text.position.place_of(page);
    }
}

/// The neighbours before their availability is known: each link that exists is available.
fn assumed(links: &Links) -> Neighbours {
    let each =
        |link: &Option<ChapterId>| link.clone().map_or(Neighbour::None, Neighbour::Available);
    Neighbours {
        previous: each(&links.previous),
        next: each(&links.next),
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

/// What the screen shows of the session, now.
#[expect(
    clippy::large_enum_variant,
    reason = "a screen holds one state, so the small variants waste nothing"
)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    /// The chapter is being opened.
    Loading,
    /// The chapter is open.
    Loaded(Loaded),
    /// The server has not finished the chapter.
    NotReady(NotReady),
    /// The server does not answer and nothing on this device opens the chapter: not an error
    /// (`READ-O2`). A network failure while the server was thought reachable gives it too. The
    /// screen shows Retry; the chapter also loads on its own when the server answers again
    /// (`READ-O4`).
    Offline(Offline),
    /// The chapter did not open, with a shared code.
    Failed(ErrorCode),
}

/// Why a page has no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageError {
    /// The chapter has no page at that position, or its text shows no such image.
    OutOfRange,
    /// No chapter is open: it is loading, not an image chapter, or it failed.
    NotLoaded,
    /// The object closed while the page was asked for.
    Closed,
    /// The chapter was loaded again while the page was asked for: the answer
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
