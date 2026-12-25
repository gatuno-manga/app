//! Ports a test replaces: a disk that misbehaves, a connection the test switches, manifests that
//! count how many are asked at once.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_downloads::{
    ByteCount, DiskSink, FileName, Link, Manifests, Partial, PlanFailure, PortFuture, Reach,
    ReachWatch, Sink, Source, WriteFailure,
};
use tokio::sync::watch;

/// How many files hold bytes and are neither finished nor dropped.
#[derive(Debug, Clone, Default)]
pub struct Writing(Arc<AtomicUsize>);

impl Writing {
    /// Whether a file holds bytes.
    #[must_use]
    pub fn any(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
}

/// A sink that tells which files hold bytes. The name of a file in the directory does not: it is
/// there before the transfer has the file.
#[derive(Debug)]
pub struct Observed {
    /// The sink.
    pub inner: Arc<dyn Sink>,
    /// What it tells.
    pub writing: Writing,
}

impl Observed {
    async fn open(&self, chapter: &ChapterId) -> Result<Box<dyn Partial>, WriteFailure> {
        let inner = self.inner.create(chapter).await?;
        Ok(Box::new(ObservedFile {
            inner,
            mark: Mark {
                writing: self.writing.clone(),
                counted: 0,
            },
        }))
    }
}

impl Sink for Observed {
    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter))
    }

    fn free(&self) -> Option<ByteCount> {
        self.inner.free()
    }
}

/// The count of one file, given back when the file ends.
#[derive(Debug)]
struct Mark {
    writing: Writing,
    counted: usize,
}

impl Mark {
    fn count(&mut self) {
        let more = 1_usize.saturating_sub(self.counted);
        self.writing.0.fetch_add(more, Ordering::SeqCst);
        self.counted = 1;
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        self.writing.0.fetch_sub(self.counted, Ordering::SeqCst);
    }
}

#[derive(Debug)]
struct ObservedFile {
    inner: Box<dyn Partial>,
    mark: Mark,
}

impl ObservedFile {
    async fn append(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        self.inner.write(bytes).await?;
        self.mark.count();
        Ok(())
    }
}

impl Partial for ObservedFile {
    fn write<'port>(
        &'port mut self,
        bytes: &'port [u8],
    ) -> PortFuture<'port, Result<(), WriteFailure>> {
        Box::pin(self.append(bytes))
    }

    fn finish(self: Box<Self>, name: &FileName) -> PortFuture<'_, Result<ByteCount, WriteFailure>> {
        self.inner.finish(name)
    }
}

/// How the disk misbehaves.
#[derive(Debug, Clone, Copy)]
pub enum Mode {
    /// A write fails with "no space left" once this many bytes have been written to a file.
    FullAfter(usize),
    /// A transfer that stops leaves its temporary file, as a process that is killed does.
    Killed,
    /// The disk says it has this much free space.
    Free(ByteCount),
}

/// The real disk, with one thing wrong.
#[derive(Debug)]
pub struct Meddled {
    inner: DiskSink,
    mode: Mode,
}

impl Meddled {
    /// A sink over `root` with the given fault.
    #[must_use]
    pub fn new(root: std::path::PathBuf, mode: Mode) -> Arc<Self> {
        Arc::new(Self {
            inner: DiskSink::new(root),
            mode,
        })
    }

    async fn open(&self, chapter: &ChapterId) -> Result<Box<dyn Partial>, WriteFailure> {
        let inner = self.inner.create(chapter).await?;
        Ok(Box::new(Wrapped {
            inner: Some(inner),
            written: 0,
            mode: self.mode,
        }))
    }
}

impl Sink for Meddled {
    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter))
    }

    fn free(&self) -> Option<ByteCount> {
        match self.mode {
            Mode::Free(bytes) => Some(bytes),
            _ => self.inner.free(),
        }
    }
}

#[derive(Debug)]
struct Wrapped {
    inner: Option<Box<dyn Partial>>,
    written: usize,
    mode: Mode,
}

impl Wrapped {
    async fn append(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        self.written = self.written.saturating_add(bytes.len());
        match (self.mode, self.inner.as_mut()) {
            (Mode::FullAfter(limit), _) if self.written > limit => Err(WriteFailure::Full),
            (_, Some(inner)) => inner.write(bytes).await,
            (_, None) => Err(WriteFailure::Other),
        }
    }

    async fn close(mut self, name: &FileName) -> Result<ByteCount, WriteFailure> {
        match self.inner.take() {
            Some(inner) => inner.finish(name).await,
            None => Err(WriteFailure::Other),
        }
    }
}

impl Partial for Wrapped {
    fn write<'port>(
        &'port mut self,
        bytes: &'port [u8],
    ) -> PortFuture<'port, Result<(), WriteFailure>> {
        Box::pin(self.append(bytes))
    }

    fn finish(self: Box<Self>, name: &FileName) -> PortFuture<'_, Result<ByteCount, WriteFailure>> {
        Box::pin((*self).close(name))
    }
}

impl Drop for Wrapped {
    fn drop(&mut self) {
        matches!(self.mode, Mode::Killed).then(|| std::mem::forget(self.inner.take()));
    }
}

/// A connection the test switches.
#[derive(Debug)]
pub struct Switch {
    sender: watch::Sender<Link>,
    /// What the check that is due will find, when one is.
    due: Option<Link>,
}

impl Switch {
    /// A connection that starts as given.
    #[must_use]
    pub fn new(start: Link) -> Arc<Self> {
        Arc::new(Self {
            sender: watch::channel(start).0,
            due: None,
        })
    }

    /// A connection as a new process has it: it seems to answer, until a check that takes a moment
    /// finds `truth`.
    #[must_use]
    pub fn unsure(truth: Link) -> Arc<Self> {
        Arc::new(Self {
            sender: watch::channel(Link::Reachable).0,
            due: Some(truth),
        })
    }

    async fn after_the_check(&self) -> Link {
        let wait = Duration::from_millis(50).saturating_mul(u32::from(self.due.is_some()));
        tokio::time::sleep(wait).await;
        self.due.map(|truth| self.find(truth)).unwrap_or_default();
        *self.sender.borrow()
    }

    fn find(&self, truth: Link) {
        let found = |now: &mut Link| std::mem::replace(now, truth) != truth;
        self.sender.send_if_modified(found);
    }

    /// Makes the server answer or not.
    pub fn set(&self, link: Link) {
        self.sender.send_replace(link);
    }
}

impl Reach for Switch {
    fn watch(&self) -> Box<dyn ReachWatch> {
        Box::new(Seen(self.sender.subscribe()))
    }

    fn settled(&self) -> PortFuture<'_, Link> {
        Box::pin(self.after_the_check())
    }
}

#[derive(Debug)]
struct Seen(watch::Receiver<Link>);

impl Seen {
    async fn next(&mut self) -> Option<Link> {
        self.0.changed().await.ok()?;
        Some(*self.0.borrow_and_update())
    }
}

impl ReachWatch for Seen {
    fn current(&self) -> Link {
        *self.0.borrow()
    }

    fn changed(&mut self) -> PortFuture<'_, Option<Link>> {
        Box::pin(self.next())
    }
}

/// Manifests that name no file, take a moment, and count how many are asked at once.
#[derive(Debug, Default)]
pub struct Counting {
    now: AtomicUsize,
    most: AtomicUsize,
    asked: AtomicUsize,
    /// How many must have been asked at once before any answer is given.
    together: usize,
}

impl Counting {
    /// Manifests that give no answer until `together` were asked at once, so that a machine too
    /// slow to ask for them in the moment an answer takes does not count fewer.
    #[must_use]
    pub fn together(together: usize) -> Self {
        Self {
            together,
            ..Self::default()
        }
    }

    /// How many manifests were asked at the same moment, at most.
    #[must_use]
    pub fn most(&self) -> usize {
        self.most.load(Ordering::SeqCst)
    }

    /// How many manifests were asked in all.
    #[must_use]
    pub fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }

    async fn answer(&self) -> Result<Vec<Source>, PlanFailure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let now = self.now.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        self.most.fetch_max(now, Ordering::SeqCst);
        all_there(self).await;
        // The moment in which one more than allowed would be seen.
        tokio::time::sleep(Duration::from_millis(100)).await;
        self.now.fetch_sub(1, Ordering::SeqCst);
        Ok(Vec::new())
    }
}

async fn all_there(counting: &Counting) {
    while counting.most() < counting.together {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

impl Manifests for Counting {
    fn plan<'port>(
        &'port self,
        _chapter: &'port ChapterId,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Vec<Source>, PlanFailure>> {
        Box::pin(self.answer())
    }
}

/// Manifests whose planning panics, so the task of the chapter dies.
#[derive(Debug, Default)]
pub struct Panicking;

impl Manifests for Panicking {
    fn plan<'port>(
        &'port self,
        _chapter: &'port ChapterId,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Vec<Source>, PlanFailure>> {
        Box::pin(explode())
    }
}

async fn explode() -> Result<Vec<Source>, PlanFailure> {
    std::future::ready(()).await;
    panic!("the manifest of the test panics")
}
