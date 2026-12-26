//! A file that gets its final name after its transfer was stopped (#864): the disk goes on with what
//! it was handed, and the directory of a deleted chapter must not come back for it.

#![cfg(test)]

pub mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_downloads::{
    ByteCount, DiskSink, FileName, Partial, PortFuture, Request, Resumed, Selection, Sink, Source,
    State, Version, WriteFailure,
};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;
use tokio::sync::Semaphore;

use common::raw::{Gate, Raw, paused};
use common::rig::{Before, Rig, Setup, images, mount, on_runtime, rig, route, until};
use common::{AKIRA, Library, book, chapter, store};

/// A disk that names a file only when the test lets it, also when nobody waits for it any more.
#[derive(Debug)]
struct SlowDisk {
    inner: DiskSink,
    /// Closed when a file is about to be named.
    reached: Arc<Semaphore>,
    /// A permit for each name.
    names: Arc<Semaphore>,
}

impl SlowDisk {
    async fn open(
        &self,
        chapter: &ChapterId,
        version: Option<&Version>,
    ) -> Result<Box<dyn Partial>, WriteFailure> {
        Ok(Box::new(SlowFile {
            inner: self.inner.create(chapter, version).await?,
            reached: Arc::clone(&self.reached),
            names: Arc::clone(&self.names),
        }))
    }
}

impl Sink for SlowDisk {
    fn saved<'port>(
        &'port self,
        chapter: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>> {
        self.inner.saved(chapter, source)
    }

    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
        version: Option<&'port Version>,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter, version))
    }

    fn settled(&self) -> PortFuture<'_, ()> {
        self.inner.settled()
    }

    fn free(&self) -> Option<ByteCount> {
        None
    }
}

#[derive(Debug)]
struct SlowFile {
    inner: Box<dyn Partial>,
    reached: Arc<Semaphore>,
    names: Arc<Semaphore>,
}

impl SlowFile {
    async fn named(self, name: FileName) -> Result<ByteCount, WriteFailure> {
        self.reached.close();
        let permit = self.names.acquire().await;
        permit.map_err(|_| WriteFailure::Other)?.forget();
        self.inner.finish(&name).await
    }

    async fn detached(self, name: FileName) -> Result<ByteCount, WriteFailure> {
        let work = tokio::spawn(self.named(name));
        work.await.unwrap_or(Err(WriteFailure::Other))
    }
}

impl Partial for SlowFile {
    fn write<'port>(
        &'port mut self,
        bytes: &'port [u8],
    ) -> PortFuture<'port, Result<(), WriteFailure>> {
        self.inner.write(bytes)
    }

    fn finish(self: Box<Self>, name: &FileName) -> PortFuture<'_, Result<ByteCount, WriteFailure>> {
        Box::pin((*self).detached(name.clone()))
    }

    fn beside(
        self: Box<Self>,
        version: Option<&Version>,
    ) -> PortFuture<'_, Result<Box<dyn Partial>, WriteFailure>> {
        self.inner.beside(version)
    }

    fn discard(self: Box<Self>) -> PortFuture<'static, ()> {
        self.inner.discard()
    }
}

struct Naming {
    _api: HttpMock,
    rig: Rig,
    disk: Arc<SlowDisk>,
}

/// The disk, and the start of an app over its directory.
fn slow_disk() -> (Arc<SlowDisk>, Before) {
    let directory = tempfile::tempdir().expect("directory");
    let disk = SlowDisk {
        inner: DiskSink::new(directory.path().to_path_buf()),
        reached: Arc::new(Semaphore::new(0)),
        names: Arc::new(Semaphore::new(0)),
    };
    let before = Before {
        database: store(),
        library: Library::new(2),
        directory,
    };
    (Arc::new(disk), before)
}

/// Chapter 1 has one page, queued.
async fn one_page() -> Naming {
    let api = HttpMock::start().await;
    let page = format!("{}/1.webp", api.uri());
    mount(&api, 1, &images(1, &book(AKIRA), &[(page, None)])).await;
    let bytes = ResponseTemplate::new(200).set_body_bytes(vec![7_u8; 9]);
    route(&api, "/1.webp", bytes).await;
    let (disk, before) = slow_disk();
    let mut setup = Setup::on(&api.uri());
    setup.sink = Some(disk.clone());
    setup.before = Some(before);
    let rig = rig(setup);
    rig.queue(&[1]).await;
    Naming {
        _api: api,
        rig,
        disk,
    }
}

async fn ask(rig: &Rig, asked: Request) {
    let one = Selection::Chapters(vec![chapter(1)]);
    rig.downloads.apply(asked, &one).await.expect("applied");
}

#[test]
fn a_chapter_deleted_as_its_file_is_named_leaves_no_directory() {
    on_runtime(async {
        let Naming { rig, disk, _api } = one_page().await;
        let mut running = rig.start();
        until("the file is to be named", || disk.reached.is_closed()).await;
        ask(&rig, Request::Delete).await;
        rig.engine.cancel(&rig.engine.scope());
        let early = tokio::time::timeout(Duration::from_millis(200), &mut running).await;
        assert!(early.is_err(), "the run ended before the disk was done");
        disk.names.add_permits(1);
        running.await.expect("joined").expect("the run ends");
        assert!(!rig.has_directory(1) && rig.is_quiet());
    });
}

#[test]
fn a_chapter_deleted_and_queued_again_as_its_file_is_named_is_downloaded() {
    on_runtime(async {
        let Naming { rig, disk, _api } = one_page().await;
        let running = rig.start();
        until("the file is to be named", || disk.reached.is_closed()).await;
        ask(&rig, Request::Delete).await;
        ask(&rig, Request::Download).await;
        disk.names.add_permits(2);
        until("the chapter is done", || rig.is(1, State::Done)).await;
        assert!(rig.file(1, "pages/0001.webp").exists());
        rig.engine.cancel(&rig.engine.scope());
        running.await.expect("joined").expect("the run ends");
    });
}

/// A disk that makes the file of a transfer only as the transfer is let go: what a delete in the
/// moment a file is opened comes to.
#[derive(Debug)]
struct LateDisk {
    inner: DiskSink,
    path: PathBuf,
    made: Arc<AtomicBool>,
}

impl LateDisk {
    async fn open(
        &self,
        chapter: &ChapterId,
        version: Option<&Version>,
    ) -> Result<Box<dyn Partial>, WriteFailure> {
        Ok(Box::new(LateFile {
            inner: Some(self.inner.create(chapter, version).await?),
            path: self.path.clone(),
            made: Arc::clone(&self.made),
        }))
    }
}

impl Sink for LateDisk {
    fn saved<'port>(
        &'port self,
        chapter: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>> {
        self.inner.saved(chapter, source)
    }

    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
        version: Option<&'port Version>,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter, version))
    }

    fn settled(&self) -> PortFuture<'_, ()> {
        self.inner.settled()
    }

    fn free(&self) -> Option<ByteCount> {
        None
    }
}

#[derive(Debug)]
struct LateFile {
    inner: Option<Box<dyn Partial>>,
    path: PathBuf,
    made: Arc<AtomicBool>,
}

impl Partial for LateFile {
    fn write<'port>(
        &'port mut self,
        bytes: &'port [u8],
    ) -> PortFuture<'port, Result<(), WriteFailure>> {
        self.inner.as_mut().expect("a file").write(bytes)
    }

    fn finish(self: Box<Self>, _: &FileName) -> PortFuture<'_, Result<ByteCount, WriteFailure>> {
        Box::pin(std::future::ready(Err(WriteFailure::Other)))
    }

    fn beside(
        self: Box<Self>,
        _: Option<&Version>,
    ) -> PortFuture<'_, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(std::future::ready(Err(WriteFailure::Other)))
    }

    fn discard(self: Box<Self>) -> PortFuture<'static, ()> {
        Box::pin(std::future::ready(()))
    }
}

impl Drop for LateFile {
    fn drop(&mut self) {
        drop(self.inner.take());
        std::fs::write(&self.path, b"late").expect("file");
        self.made.store(true, Ordering::SeqCst);
    }
}

/// Chapter 1 stopped in the middle of its page, and whether its late file was made.
async fn mid_page() -> (HttpMock, Raw, Rig, Arc<AtomicBool>) {
    let (api, raw, gate) = (HttpMock::start().await, Raw::start(), Gate::new());
    raw.serve("/1.webp", vec![paused(b"one", b"two", &gate)]);
    let pages = [(raw.url("/1.webp"), None)];
    mount(&api, 1, &images(1, &book(AKIRA), &pages)).await;
    let directory = tempfile::tempdir().expect("directory");
    let made = Arc::new(AtomicBool::new(false));
    let name = format!(".partial/{}.part", chapter(1).as_str());
    let mut setup = Setup::on(&api.uri());
    setup.sink = Some(Arc::new(LateDisk {
        inner: DiskSink::new(directory.path().to_path_buf()),
        path: directory.path().join(name),
        made: Arc::clone(&made),
    }));
    setup.before = Some(Before {
        database: store(),
        library: Library::new(2),
        directory,
    });
    let rig = rig(setup);
    rig.queue(&[1]).await;
    (api, raw, rig, made)
}

#[test]
fn a_file_made_after_its_chapter_was_deleted_goes_while_the_run_lives() {
    on_runtime(async {
        let (_api, _raw, rig, made) = mid_page().await;
        let _running = rig.start();
        until("mid-file", || rig.is_writing()).await;
        ask(&rig, Request::Delete).await;
        until("the file is made", || made.load(Ordering::SeqCst)).await;
        until("the file is gone", || rig.is_quiet()).await;
    });
}

#[test]
fn a_file_made_after_its_chapter_was_deleted_goes_with_the_end_of_the_run() {
    on_runtime(async {
        let (_api, _raw, rig, made) = mid_page().await;
        let _running = rig.start();
        until("mid-file", || rig.is_writing()).await;
        ask(&rig, Request::Delete).await;
        rig.engine.cancel_and_wait().await;
        assert!(made.load(Ordering::SeqCst));
        assert!(rig.is_quiet());
    });
}
