//! The ports of the session over `downloads`, `content` and `images`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_content::{Content, ContentError, Loaded, Manifest};
use gatuno_core::{Ask, BookId, ChapterId};
use gatuno_downloads::{Availability, Damage, Downloaded, Opened, Reading};
use gatuno_http::{Http, Reachability};
use gatuno_images::{ImageError, Images, PageResource};

use crate::domain::{
    ChapterManifests, ChapterName, DownloadedChapter, DownloadedChapters, Held, Pace, PageFailure,
    PageFiles, PageRequest, PortFuture, Reach, ServerReach, Watcher, Watching,
};

/// The downloaded copies, opened through [`Reading`].
#[derive(Debug, Clone)]
pub struct ReadingDownloads {
    reading: Arc<Reading>,
}

impl ReadingDownloads {
    /// The port over the read side of the downloads.
    #[must_use]
    pub const fn new(reading: Arc<Reading>) -> Self {
        Self { reading }
    }
}

impl DownloadedChapters for ReadingDownloads {
    fn open<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Option<DownloadedChapter>> {
        Box::pin(open_copy(Arc::clone(&self.reading), chapter.clone()))
    }

    fn held(&self, chapter: &ChapterId) -> Held {
        let found = self.reading.availability(chapter);
        found.map_or(Held::NotDownloaded, held_of)
    }

    fn watch_held(&self, chapter: &ChapterId) -> Watcher<Held> {
        Box::new(HeldWatch {
            inner: self.reading.watch(chapter),
        })
    }
}

const fn held_of(availability: Availability) -> Held {
    match availability {
        Availability::Downloaded => Held::Downloaded,
        Availability::NotDownloaded => Held::NotDownloaded,
    }
}

#[derive(Debug)]
struct HeldWatch {
    inner: gatuno_downloads::Watch<Availability>,
}

impl HeldWatch {
    async fn next(&mut self) -> Option<Held> {
        self.inner.changed().await.map(held_of)
    }
}

impl Watching<Held> for HeldWatch {
    fn current(&self) -> Held {
        held_of(self.inner.current())
    }

    fn changed(&mut self) -> PortFuture<'_, Option<Held>> {
        Box::pin(self.next())
    }
}

/// The reachability of the client.
#[derive(Debug, Clone)]
pub struct HttpReach {
    http: Arc<Http>,
}

impl HttpReach {
    /// The port over the client.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }
}

impl ServerReach for HttpReach {
    fn watch(&self) -> Watcher<Reach> {
        Box::new(ReachWatch {
            inner: self.http.reachability(),
        })
    }
}

const fn reach_of(reachability: Reachability) -> Reach {
    match reachability {
        Reachability::Reachable => Reach::Reachable,
        Reachability::Unreachable => Reach::Unreachable,
    }
}

#[derive(Debug)]
struct ReachWatch {
    inner: gatuno_http::Watch<Reachability>,
}

impl ReachWatch {
    async fn next(&mut self) -> Option<Reach> {
        self.inner.changed().await.map(reach_of)
    }
}

impl Watching<Reach> for ReachWatch {
    fn current(&self) -> Reach {
        reach_of(self.inner.current())
    }

    fn changed(&mut self) -> PortFuture<'_, Option<Reach>> {
        Box::pin(self.next())
    }
}

/// Opens the copy off the async threads: it reads the metadata of every file under one lock.
async fn open_copy(reading: Arc<Reading>, chapter: ChapterId) -> Option<DownloadedChapter> {
    let opened = tokio::task::spawn_blocking(move || reading.open(&chapter)).await;
    match opened {
        Ok(Ok(Opened::Ready(found))) => Some(copy_of(&found)),
        Ok(Ok(Opened::Damaged(damage))) => broken(&damage),
        Ok(Ok(Opened::NotDownloaded)) => None,
        Ok(Err(error)) => unread(&error),
        Err(error) => unread(&error),
    }
}

fn copy_of(found: &Downloaded) -> DownloadedChapter {
    DownloadedChapter {
        manifest: found.manifest().clone(),
        files: found
            .files()
            .iter()
            .map(|file| file.path().to_path_buf())
            .collect(),
    }
}

fn broken(damage: &Damage) -> Option<DownloadedChapter> {
    tracing::warn!(?damage, "a downloaded chapter is broken, reading online");
    None
}

fn unread(error: &dyn std::error::Error) -> Option<DownloadedChapter> {
    tracing::warn!(%error, "the downloads could not be read, reading online");
    None
}

/// The manifests of `content`.
#[derive(Debug, Clone)]
pub struct ContentManifests {
    content: Arc<Content>,
}

impl ContentManifests {
    /// The port over `content`.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }
}

impl ChapterManifests for ContentManifests {
    fn manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>> {
        Box::pin(self.content.chapter_manifest_asking(chapter, ask))
    }

    fn book_title(&self, book: &BookId) -> Option<String> {
        let saved = self.content.book(book).ok()??;
        Some(saved.title)
    }

    fn chapter_name(&self, chapter: &ChapterId) -> Option<ChapterName> {
        let saved = self.content.chapter(chapter).ok()??;
        Some(ChapterName {
            chapter_id: saved.chapter_id,
            title: saved.title,
            number: saved.index.to_string(),
        })
    }
}

/// The page cache of `images`.
#[derive(Debug, Clone)]
pub struct DiskPages {
    images: Arc<Images>,
}

impl DiskPages {
    /// The port over the images capability.
    #[must_use]
    pub const fn new(images: Arc<Images>) -> Self {
        Self { images }
    }
}

fn resource_of(request: &PageRequest) -> PageResource {
    PageResource {
        resource_id: request.resource_id.clone(),
        source: request.source.clone(),
        pace: match request.pace {
            Pace::Free => gatuno_images::Pace::Free,
            Pace::Limited => gatuno_images::Pace::Limited,
        },
    }
}

impl PageFiles for DiskPages {
    fn fetch<'port>(
        &'port self,
        request: &'port PageRequest,
    ) -> PortFuture<'port, Result<PathBuf, PageFailure>> {
        Box::pin(page_file(&self.images, request))
    }

    fn may_ask_again<'port>(&'port self, request: &'port PageRequest) -> PortFuture<'port, bool> {
        Box::pin(self.images.may_ask_page_again(resource_of(request)))
    }

    fn missing(&self, request: &PageRequest) {
        self.images.page_missing(&resource_of(request));
    }

    fn undecodable(&self, request: &PageRequest, file: &Path) {
        self.images.page_undecodable(&resource_of(request), file);
    }

    fn present(&self, file: &Path) -> bool {
        file.metadata().is_ok_and(|found| found.is_file())
    }
}

async fn page_file(images: &Images, request: &PageRequest) -> Result<PathBuf, PageFailure> {
    let page = images.page(resource_of(request)).await;
    page.map_err(failure_of)
}

const fn failure_of(error: ImageError) -> PageFailure {
    match error {
        ImageError::TooLarge => PageFailure::TooLarge,
        ImageError::NotAnImage => PageFailure::NotAnImage,
        ImageError::Unreachable => PageFailure::Unreachable,
        ImageError::Miss => PageFailure::Miss,
    }
}
