//! The ports of the session over `downloads`, `content` and `images`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_content::{Content, ContentError, Loaded, Manifest};
use gatuno_core::ChapterId;
use gatuno_downloads::{Damage, Downloaded, Opened, Reading};
use gatuno_images::{ImageError, Images, PageResource};

use crate::domain::{
    ChapterManifests, DownloadedChapter, DownloadedChapters, PageFailure, PageFiles, PageRequest,
    PortFuture,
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
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>> {
        Box::pin(self.content.chapter_manifest(chapter))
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
    }
}

impl PageFiles for DiskPages {
    fn fetch<'port>(
        &'port self,
        request: &'port PageRequest,
    ) -> PortFuture<'port, Result<PathBuf, PageFailure>> {
        Box::pin(page_file(&self.images, request))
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
