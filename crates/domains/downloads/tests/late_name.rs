//! A file that gets its final name after its transfer was stopped (#864): the disk goes on with what
//! it was handed, and the directory of a deleted chapter must not come back for it.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_downloads::{
    ByteCount, DiskSink, FileName, Partial, PortFuture, Request, Selection, Sink, State,
    WriteFailure,
};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;
use tokio::sync::Semaphore;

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
    async fn open(&self, chapter: &ChapterId) -> Result<Box<dyn Partial>, WriteFailure> {
        Ok(Box::new(SlowFile {
            inner: self.inner.create(chapter).await?,
            reached: Arc::clone(&self.reached),
            names: Arc::clone(&self.names),
        }))
    }
}

impl Sink for SlowDisk {
    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter))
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
