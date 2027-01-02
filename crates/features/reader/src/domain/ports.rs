//! The ports of the session. `adapters` implements them over `downloads`, `content` and `images`.

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use gatuno_content::{ContentError, DocumentFormat, Loaded, Manifest};
use gatuno_core::{Ask, BookId, ChapterId, ErrorCode};

use crate::domain::{ChapterName, Document, ImageSource, ParseError, TextFormat};

use crate::domain::offline::{Held, Reach};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// A downloaded chapter that is whole: its manifest and the file of every page, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadedChapter {
    /// The manifest stored with the download.
    pub manifest: Manifest,
    /// The file of page `n` at index `n`. Paths never leave Rust.
    pub files: Vec<PathBuf>,
}

/// The downloaded copies (`READ-O1`).
pub trait DownloadedChapters: Send + Sync + fmt::Debug {
    /// Opens a downloaded chapter, which also checks its files. `None` for a chapter that is not
    /// downloaded, whose download is broken (it is paused by the call) or whose records could not
    /// be read: the caller goes online in each case.
    fn open<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Option<DownloadedChapter>>;

    /// Whether a chapter is downloaded, from its record alone.
    fn held(&self, chapter: &ChapterId) -> Held;

    /// [`DownloadedChapters::held`] as a value that tells when it changes.
    fn watch_held(&self, chapter: &ChapterId) -> Watcher<Held>;
}

/// A value that tells when it changes.
pub trait Watching<T>: Send + fmt::Debug {
    /// The value now.
    fn current(&self) -> T;

    /// Waits for the next change and gives the value then; `None` when the source is gone.
    fn changed(&mut self) -> PortFuture<'_, Option<T>>;
}

/// A boxed [`Watching`].
pub type Watcher<T> = Box<dyn Watching<T>>;

/// Whether the server answers: the reachability of `http`, which the crate watches itself.
pub trait ServerReach: Send + Sync + fmt::Debug {
    /// A watcher of the value. A change that happens after it is made is seen by it.
    fn watch(&self) -> Watcher<Reach>;
}

/// The manifests of `content`, network first with the cache as the offline source.
pub trait ChapterManifests: Send + Sync + fmt::Debug {
    /// The manifest of a chapter and where it came from.
    fn manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>>;

    /// The saved title of a book; `None` when this device has none. It reads the store and
    /// asks the server nothing.
    fn book_title(&self, _book: &BookId) -> Option<String> {
        None
    }

    /// The saved names of a chapter; `None` when this device has no row of it. It reads the
    /// store and asks the server nothing.
    fn chapter_name(&self, _chapter: &ChapterId) -> Option<ChapterName> {
        None
    }
}

/// How the download of a page shares the client with the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pace {
    /// It starts at once: a page of the list the api gave.
    Free,
    /// A few at once, each with a deadline: an image of a text, which can name any number.
    Limited,
}

/// A page asked of the page cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRequest {
    /// The id of the page on its server, which with the server origin is the cache key.
    pub resource_id: String,
    /// Where the page is: a path of the server or a full URL.
    pub source: String,
    /// How its download shares the client with the others.
    pub pace: Pace,
}

/// Where an image of a text chapter is, from the reference the chapter wrote (#785).
pub trait ImageAddresses: Send + Sync + fmt::Debug {
    /// The request for `source`, written in the text of `chapter`: a full URL, resolved as a URL
    /// and never decoded, at [`Pace::Limited`]. `None` when there is no server, or the reference
    /// is not one to fetch.
    fn address(&self, chapter: &ChapterId, source: &ImageSource) -> Option<PageRequest>;
}

/// Why the page cache gave no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFailure {
    /// The image is over the maximum size.
    TooLarge,
    /// The response is not an image.
    NotAnImage,
    /// The server does not answer; the cache is not read then.
    Unreachable,
    /// Any other cause.
    Miss,
}

/// The page cache and the disk under it.
pub trait PageFiles: Send + Sync + fmt::Debug {
    /// The file of a page: the cached one while the server answers, else a download.
    fn fetch<'port>(
        &'port self,
        request: &'port PageRequest,
    ) -> PortFuture<'port, Result<PathBuf, PageFailure>>;

    /// Waits until `request`, whose [`PageFiles::fetch`] just failed, may be fetched again;
    /// false at once when it may not.
    fn may_ask_again<'port>(&'port self, request: &'port PageRequest) -> PortFuture<'port, bool>;

    /// Reports that the file served for `request` was not there when it was opened.
    fn missing(&self, request: &PageRequest);

    /// Reports that `file`, served for `request`, was there and did not decode.
    fn undecodable(&self, request: &PageRequest, file: &Path);

    /// Whether `file` is there, from its metadata.
    fn present(&self, file: &Path) -> bool;
}

/// The most bytes a document file fetched online may have: 128 MiB.
///
/// A document is one file the size of a book, so its limit is above the 20 MiB of a page image
/// and below what a phone should hold for one chapter.
pub const MAX_DOCUMENT_BYTES: u64 = 128 * 1024 * 1024;

/// The parser of the text of a chapter (`ParseText`, #477), as the session sees it.
pub trait TextParsing: Send + Sync + fmt::Debug {
    /// Parses `input`, written in `format`.
    ///
    /// # Errors
    ///
    /// [`ParseError::TooLarge`] for an input over the limit of the parser.
    fn parse(&self, format: TextFormat, input: &[u8]) -> Result<Document, ParseError>;
}

/// A document file asked of the document cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRequest {
    /// Where the file is: a path of the server or a full URL.
    pub source: String,
    /// PDF or EPUB, which names the file and is checked against its first bytes.
    pub format: DocumentFormat,
    /// The size the api declared, when it did: over [`MAX_DOCUMENT_BYTES`] it is refused
    /// without a request.
    pub declared: Option<u64>,
}

/// Why the document cache gave no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFailure {
    /// The file is over [`MAX_DOCUMENT_BYTES`].
    TooLarge,
    /// The response is not a file of the format asked for.
    NotADocument,
    /// The server does not answer; the cache is not read then (decision 53).
    Unreachable,
    /// The body did not arrive within the deadline of one download.
    Timeout,
    /// The server answered with a failure that has a shared code.
    Code(ErrorCode),
    /// Any other cause.
    Miss,
}

/// The document cache and the disk under it.
pub trait DocumentFiles: Send + Sync + fmt::Debug {
    /// The file of a document: the cached copy while the server answers, else a download.
    fn fetch<'port>(
        &'port self,
        request: &'port DocumentRequest,
    ) -> PortFuture<'port, Result<PathBuf, DocumentFailure>>;

    /// Reports that the file served for `request` was not there when it was opened: it is
    /// dropped, and the next fetch downloads it again.
    fn missing(&self, request: &DocumentRequest);
}
