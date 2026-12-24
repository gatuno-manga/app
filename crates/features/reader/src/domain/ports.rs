//! The ports of the session. `adapters` implements them over `downloads`, `content` and `images`.

use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

use gatuno_content::{ContentError, Loaded, Manifest};
use gatuno_core::ChapterId;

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
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>>;
}

/// A page asked of the page cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageRequest {
    /// The id of the page on its server, which with the server origin is the cache key.
    pub resource_id: String,
    /// Where the page is: a path of the server or a full URL.
    pub source: String,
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

    /// Reports that the file served for `request` was not there when it was opened.
    fn missing(&self, request: &PageRequest);

    /// Reports that `file`, served for `request`, was there and did not decode.
    fn undecodable(&self, request: &PageRequest, file: &Path);

    /// Whether `file` is there, from its metadata.
    fn present(&self, file: &Path) -> bool;
}
