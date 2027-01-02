//! Ports a test replaces: a disk that misbehaves, a connection the test switches, manifests that
//! count how many are asked at once.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_downloads::{
    ByteCount, DiskSink, FileName, Link, Manifests, Partial, Planned, PortFuture, Reach,
    ReachWatch, Resumed, Sink, Source, Unplanned, Version, WriteFailure,
};
use tokio::sync::watch;

/// How many files hold bytes and are neither finished nor dropped.
#[derive(Debug, Clone, Default)]
pub struct Writing {
    files: Arc<AtomicUsize>,
    bytes: Arc<AtomicUsize>,
}

impl Writing {
    /// Whether a file holds bytes.
    #[must_use]
    pub fn any(&self) -> bool {
        self.files.load(Ordering::SeqCst) > 0
    }

    /// How many bytes the files took since the start, each after its write came back.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.bytes.load(Ordering::SeqCst)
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
    fn watched(&self, inner: Box<dyn Partial>) -> Box<dyn Partial> {
        Box::new(ObservedFile {
            inner,
            mark: Mark {
                writing: self.writing.clone(),
                counted: 0,
            },
        })
    }

    async fn reopen(&self, chapter: &ChapterId, source: &Source) -> Option<Resumed> {
        let Resumed { saved, partial } = self.inner.saved(chapter, source).await?;
        let partial = self.watched(partial);
        Some(Resumed { saved, partial })
    }

    async fn open(
        &self,
        chapter: &ChapterId,
        version: Option<&Version>,
    ) -> Result<Box<dyn Partial>, WriteFailure> {
        Ok(self.watched(self.inner.create(chapter, version).await?))
    }
}

impl Sink for Observed {
    fn saved<'port>(
        &'port self,
        chapter: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>> {
        Box::pin(self.reopen(chapter, source))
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
        self.writing.files.fetch_add(more, Ordering::SeqCst);
        self.counted = 1;
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        self.writing.files.fetch_sub(self.counted, Ordering::SeqCst);
    }
}

#[derive(Debug)]
struct ObservedFile {
    inner: Box<dyn Partial>,
    mark: Mark,
}

impl ObservedFile {
    async fn another(self, version: Option<&Version>) -> Result<Box<dyn Partial>, WriteFailure> {
        let Self { inner, mark } = self;
        let inner = inner.beside(version).await?;
        Ok(Box::new(Self { inner, mark }))
    }

    async fn append(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        self.inner.write(bytes).await?;
        self.mark.count();
        let taken = &self.mark.writing.bytes;
        taken.fetch_add(bytes.len(), Ordering::SeqCst);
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

    fn beside(
        self: Box<Self>,
        version: Option<&Version>,
    ) -> PortFuture<'_, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin((*self).another(version))
    }

    fn discard(self: Box<Self>) -> PortFuture<'static, ()> {
        self.inner.discard()
    }
}

fn nothing() -> PortFuture<'static, ()> {
    Box::pin(std::future::ready(()))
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

    fn wrapped(&self, inner: Box<dyn Partial>) -> Box<dyn Partial> {
        Box::new(Wrapped {
            inner: Some(inner),
            written: 0,
            mode: self.mode,
        })
    }

    async fn reopen(&self, chapter: &ChapterId, source: &Source) -> Option<Resumed> {
        let Resumed { saved, partial } = self.inner.saved(chapter, source).await?;
        let partial = self.wrapped(partial);
        Some(Resumed { saved, partial })
    }

    async fn open(
        &self,
        chapter: &ChapterId,
        version: Option<&Version>,
    ) -> Result<Box<dyn Partial>, WriteFailure> {
        Ok(self.wrapped(self.inner.create(chapter, version).await?))
    }
}

impl Sink for Meddled {
    fn saved<'port>(
        &'port self,
        chapter: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>> {
        Box::pin(self.reopen(chapter, source))
    }

    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
        version: Option<&'port Version>,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter, version))
    }

    /// The files of a killed process are never let go.
    fn settled(&self) -> PortFuture<'_, ()> {
        match self.mode {
            Mode::Killed => Box::pin(std::future::ready(())),
            _ => self.inner.settled(),
        }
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
    /// The disk is full: as the real one does, it lets go of the file.
    async fn fill(&mut self) -> WriteFailure {
        let inner = self.inner.take().map(Partial::discard);
        inner
            .unwrap_or_else(|| Box::pin(std::future::ready(())))
            .await;
        WriteFailure::Full
    }

    async fn append(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        self.written = self.written.saturating_add(bytes.len());
        match (self.mode, self.inner.as_mut()) {
            (Mode::FullAfter(limit), _) if self.written > limit => Err(self.fill().await),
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

async fn another(
    inner: Option<Box<dyn Partial>>,
    mode: Mode,
    version: Option<&Version>,
) -> Result<Box<dyn Partial>, WriteFailure> {
    let inner = inner.ok_or(WriteFailure::Other)?.beside(version).await?;
    Ok(Box::new(Wrapped {
        inner: Some(inner),
        written: 0,
        mode,
    }))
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

    fn beside(
        mut self: Box<Self>,
        version: Option<&Version>,
    ) -> PortFuture<'_, Result<Box<dyn Partial>, WriteFailure>> {
        let (inner, mode) = (self.inner.take(), self.mode);
        Box::pin(another(inner, mode, version))
    }

    fn discard(mut self: Box<Self>) -> PortFuture<'static, ()> {
        let inner = self.inner.take();
        inner.map_or_else(nothing, Partial::discard)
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
    /// What the connection becomes right after each answer of the check, when it does.
    then: Option<Link>,
}

impl Switch {
    /// A connection that starts as given.
    #[must_use]
    pub fn new(start: Link) -> Arc<Self> {
        Arc::new(Self {
            sender: watch::channel(start).0,
            due: None,
            then: None,
        })
    }

    /// A connection as a new process has it: it seems to answer, until a check that takes a moment
    /// finds `truth`.
    #[must_use]
    pub fn unsure(truth: Link) -> Arc<Self> {
        Arc::new(Self {
            sender: watch::channel(Link::Reachable).0,
            due: Some(truth),
            then: None,
        })
    }

    /// A connection that answers and is gone as soon as somebody was told so by the check.
    #[must_use]
    pub fn falling() -> Arc<Self> {
        Arc::new(Self {
            sender: watch::channel(Link::Reachable).0,
            due: None,
            then: Some(Link::Unreachable),
        })
    }

    async fn after_the_check(&self) -> Link {
        let wait = Duration::from_millis(50).saturating_mul(u32::from(self.due.is_some()));
        tokio::time::sleep(wait).await;
        self.due.map(|truth| self.find(truth)).unwrap_or_default();
        let told = *self.sender.borrow();
        self.then.map(|next| self.find(next)).unwrap_or_default();
        told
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

    async fn answer(&self) -> Result<Vec<Source>, Unplanned> {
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

impl Counting {
    async fn planned(&self) -> Result<Planned, Unplanned> {
        self.answer().await.map(Into::into)
    }
}

impl Manifests for Counting {
    fn plan<'port>(
        &'port self,
        _chapter: &'port ChapterId,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        Box::pin(self.planned())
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
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        Box::pin(explode())
    }
}

async fn explode() -> Result<Planned, Unplanned> {
    std::future::ready(()).await;
    panic!("the manifest of the test panics")
}
