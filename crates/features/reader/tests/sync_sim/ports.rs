//! The ports of the reader: the real `progress`, an image chapter of ten pages that is there at
//! once, and nothing else. [`Dying`] is the process that dies as its reader is told.

use std::future::{pending, ready};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use gatuno_testkit::time::sleep;

use gatuno_content::{
    Chapter, ChapterContent, ChapterKind, ContentError, Loaded, Manifest, Origin, PageImage,
};
use gatuno_core::{Ask, ChapterId};
use gatuno_progress::{ChapterProgress, Held as HeldMove, Progress};
use gatuno_reader::adapters::StoredReports;
use gatuno_reader::application::Ports;
use gatuno_reader::domain::{
    Attending, ChapterManifests, Document, DocumentFailure, DocumentFiles, DocumentRequest,
    DownloadedChapter, DownloadedChapters, Following, Held, ImageAddresses, ImageSource, News,
    PageFailure, PageFiles, PageRequest, ParseError, PortFuture, ProgressLog, ProgressWriter,
    Reach, ServerReach, TextFormat, TextParsing, Watcher, Watching,
};

use super::common::book;

/// The pages of every chapter.
pub const PAGES: u32 = 10;

/// A value that never changes.
#[derive(Debug)]
struct Still<T>(T);

impl<T: Clone + Send + std::fmt::Debug> Watching<T> for Still<T> {
    fn current(&self) -> T {
        self.0.clone()
    }

    fn changed(&mut self) -> PortFuture<'_, Option<T>> {
        Box::pin(pending())
    }
}

/// Everything the session asks but `progress`.
#[derive(Debug)]
struct Fixed;

impl DownloadedChapters for Fixed {
    fn open<'port>(
        &'port self,
        _: &'port ChapterId,
    ) -> PortFuture<'port, Option<DownloadedChapter>> {
        Box::pin(ready(None))
    }

    fn held(&self, _: &ChapterId) -> Held {
        Held::NotDownloaded
    }

    fn watch_held(&self, _: &ChapterId) -> Watcher<Held> {
        Box::new(Still(Held::NotDownloaded))
    }
}

impl ServerReach for Fixed {
    fn watch(&self) -> Watcher<Reach> {
        Box::new(Still(Reach::Reachable))
    }
}

fn manifest_of(chapter: &ChapterId) -> Manifest {
    let page = |index| PageImage {
        index,
        url: format!("/pages/{index}"),
        metadata: None,
    };
    Manifest {
        chapter: Chapter {
            chapter_id: chapter.clone(),
            book_id: book(1),
            title: None,
            index: 1.0,
            language_code: "en".to_owned(),
            kind: ChapterKind::Image,
            status: None,
            neighbours: None,
            server_read: gatuno_content::ServerRead::Unknown,
        },
        content: ChapterContent::Images {
            pages: (0..PAGES).map(page).collect(),
        },
        scan_groups: Vec::new(),
    }
}

impl ChapterManifests for Fixed {
    fn manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>> {
        let found = Loaded {
            value: manifest_of(chapter),
            origin: Origin::Server,
        };
        Box::pin(ready(Ok(found)))
    }
}

impl PageFiles for Fixed {
    fn fetch<'port>(
        &'port self,
        _: &'port PageRequest,
    ) -> PortFuture<'port, Result<PathBuf, PageFailure>> {
        Box::pin(ready(Err(PageFailure::Miss)))
    }

    fn may_ask_again<'port>(&'port self, _: &'port PageRequest) -> PortFuture<'port, bool> {
        Box::pin(ready(false))
    }

    fn missing(&self, _: &PageRequest) {}

    fn undecodable(&self, _: &PageRequest, _: &Path) {}

    fn present(&self, _: &Path) -> bool {
        false
    }
}

impl ImageAddresses for Fixed {
    fn address(&self, _: &ChapterId, _: &ImageSource) -> Option<PageRequest> {
        None
    }
}

impl DocumentFiles for Fixed {
    fn fetch<'port>(
        &'port self,
        _: &'port DocumentRequest,
    ) -> PortFuture<'port, Result<PathBuf, DocumentFailure>> {
        Box::pin(ready(Err(DocumentFailure::Miss)))
    }

    fn missing(&self, _: &DocumentRequest) {}
}

impl TextParsing for Fixed {
    fn parse(&self, _: TextFormat, _: &[u8]) -> Result<Document, ParseError> {
        Err(ParseError::TooLarge)
    }
}

/// Whether the process is to die when the reader is next told something, and whether it did.
#[derive(Debug, Default)]
pub struct Death {
    /// Set to die at the next news.
    pub armed: AtomicBool,
    /// It died: the run stored the server's row and the reader never said it saw it.
    pub died: AtomicBool,
    /// How many seconds the next position takes to reach the reader, once the run stored it.
    pub late: AtomicU64,
    /// The positions on their way to readers: the moves of those are held.
    pub waiting: AtomicU64,
}

/// The real reports, over a process that can die between the store and `seen()`.
#[derive(Debug)]
struct Dying {
    reports: StoredReports,
    death: Arc<Death>,
}

#[derive(Debug)]
struct Told {
    following: Box<dyn Following>,
    death: Arc<Death>,
    /// Whether a position is on its way to this reader.
    late: AtomicBool,
}

impl Told {
    fn arrived(&self) {
        if self.late.swap(false, Ordering::SeqCst) {
            self.death.waiting.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

impl Drop for Told {
    fn drop(&mut self) {
        // A reader that dies as it is told keeps its moves held.
        if !self.death.died.load(Ordering::SeqCst) {
            self.arrived();
        }
    }
}

impl Following for Told {
    fn news(&mut self) -> News<'_> {
        Box::pin(async move {
            let news = self.following.news().await;
            let late = self.death.late.swap(0, Ordering::SeqCst);
            if news.is_some() && late > 0 {
                if !self.late.swap(true, Ordering::SeqCst) {
                    self.death.waiting.fetch_add(1, Ordering::SeqCst);
                }
                sleep(Duration::from_secs(late)).await;
            }
            if self.death.armed.swap(false, Ordering::SeqCst) {
                self.death.died.store(true, Ordering::SeqCst);
                pending::<()>().await;
            }
            news
        })
    }

    fn seen(&mut self) -> HeldMove {
        let held = self.following.seen();
        self.arrived();
        held
    }

    fn attendance(&self) -> Box<dyn Attending> {
        self.following.attendance()
    }
}

impl ProgressLog for Dying {
    fn begin(&self) -> Arc<dyn ProgressWriter> {
        self.reports.begin()
    }

    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress> {
        self.reports.kept(chapter)
    }

    fn follow(&self, chapter: &ChapterId) -> Option<Box<dyn Following>> {
        let following = self.reports.follow(chapter)?;
        let death = Arc::clone(&self.death);
        let late = AtomicBool::new(false);
        Some(Box::new(Told {
            following,
            death,
            late,
        }))
    }

    fn opened(&self) {
        self.reports.opened();
    }

    fn send_now(&self) {
        self.reports.send_now();
    }
}

/// The ports of the session over `progress`.
#[must_use]
pub fn ports(progress: &Progress, death: &Arc<Death>) -> Ports {
    let fixed = Arc::new(Fixed);
    let reports = StoredReports::new(Arc::new(progress.clone()));
    Ports {
        downloads: fixed.clone(),
        manifests: fixed.clone(),
        pages: fixed.clone(),
        images: fixed.clone(),
        documents: fixed.clone(),
        texts: fixed.clone(),
        progress: Arc::new(Dying {
            reports,
            death: Arc::clone(death),
        }),
        server: fixed,
    }
}
