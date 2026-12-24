//! What an opened chapter reports to `progress`.
//!
//! One [`Reporter`] per session. [`Reporter::visible`] only records the page and, when nothing
//! is saving, starts a task that saves it off the screen's path: a report never waits on the
//! store, and an idle session holds no task. The task saves the open first, then the pages as
//! they come, coalesced: the pages that arrived while a save ran become one save of the highest,
//! which is what `progress` would keep of them (the highest page wins). The read mark is asked
//! for at most once per reporter, that is once per opened chapter (`READ-C25`); a change of
//! chapter makes a new reporter and so resets the guard. Dropping the reporter does not stop a
//! save that runs: the task saves what is pending before it ends, which is the final flush. A
//! page that is not above the highest one already reported is not queued at all (`progress`
//! keeps the highest, so it would store nothing): a backwards swipe and a repeated page cost no
//! task and no write. A scope that `progress` cancelled (sign-out) stops the reports with
//! nothing stored; a scope that changed (a guest signed in) gets one new writer under the new
//! scope and the reports go on, and a second change stops them.
//!
//! The functions that branch are free functions: the lints of the workspace allow two levels of
//! nesting, and a method of an `impl` already is one.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ChapterId;
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use tokio::task::JoinError;

use crate::domain::{Loaded, ProgressLog, ProgressWriter, Reached, ReadState, ReportFailure};

/// Whether the read mark was asked for in this session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marked {
    Not,
    Done,
}

/// Whether a task is saving now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Saving {
    Idle,
    Running,
    /// The scope ended: nothing is stored any more.
    Stopped,
}

/// Whether the writer was already replaced after a change of scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WriterScope {
    First,
    Replaced,
}

/// What a save needs: the writer, the chapter and the guard of the read mark.
#[derive(Debug)]
struct Work {
    log: Arc<dyn ProgressLog>,
    writer: Arc<dyn ProgressWriter>,
    scope: WriterScope,
    reached: Reached,
    marked: Marked,
}

#[derive(Debug)]
struct Queue {
    /// The highest page reported and not saved yet.
    pending: Option<u32>,
    /// The highest page queued so far: a page not above it is not queued.
    top: Option<u32>,
    saving: Saving,
    /// Answered when everything pending is saved.
    waiters: Vec<oneshot::Sender<()>>,
    /// Held by the task that saves; back here when it is done.
    work: Option<Work>,
}

#[derive(Debug)]
struct Inner {
    queue: Mutex<Queue>,
    current: AtomicU32,
    /// The last page index of an image chapter; none for a chapter whose pages are not counted.
    last: Option<u32>,
    runtime: Handle,
}

impl Queue {
    const fn new(work: Work) -> Self {
        Self {
            pending: None,
            top: None,
            saving: Saving::Idle,
            waiters: Vec::new(),
            work: Some(work),
        }
    }
}

fn work_of(log: &Arc<dyn ProgressLog>, loaded: &Loaded, total: Option<u32>) -> Work {
    Work {
        log: Arc::clone(log),
        writer: log.begin(),
        scope: WriterScope::First,
        reached: Reached {
            book: loaded.book_id.clone(),
            chapter: loaded.chapter_id.clone(),
            content_type: loaded.content_type,
            total_pages: total,
            page: loaded.start_page,
        },
        marked: Marked::Not,
    }
}

/// The reports of one opened chapter.
#[derive(Debug)]
pub struct Reporter {
    inner: Arc<Inner>,
}

impl Reporter {
    /// Starts the reports of `loaded` on `runtime`: the open is saved at once by a task.
    #[must_use]
    pub fn start(log: &Arc<dyn ProgressLog>, runtime: &Handle, loaded: &Loaded) -> Self {
        // A document chapter has no page count and is neither completed nor marked read here:
        // its progress (a PDF page, an EPUB location) is a follow-up (#759).
        let total = total_of(loaded);
        let inner = Arc::new(Inner {
            queue: Mutex::new(Queue::new(work_of(log, loaded, total))),
            current: AtomicU32::new(loaded.start_page),
            last: total.map(|each| each.saturating_sub(1)),
            runtime: runtime.clone(),
        });
        enqueue(&inner, loaded.start_page);
        Self { inner }
    }

    /// A page became visible. A page past the end of an image chapter is ignored. It returns at
    /// once.
    pub fn visible(&self, page: u32) {
        let within = self.inner.last.is_none_or(|last| page <= last);
        record(&self.inner, within.then_some(page));
    }

    /// The page the reader is on.
    #[must_use]
    pub fn page(&self) -> u32 {
        self.inner.current.load(Ordering::Acquire)
    }

    /// A handle that waits until everything reported so far is saved.
    #[must_use]
    pub fn flusher(&self) -> Flusher {
        Flusher {
            inner: Arc::clone(&self.inner),
        }
    }
}

/// Waits for the reports queued at one moment to be saved.
#[derive(Debug, Clone)]
pub struct Flusher {
    inner: Arc<Inner>,
}

impl Flusher {
    /// Returns when every report queued before the call is saved, or the reports stopped.
    pub async fn wait(self) {
        let answer = wait_slot(&self.inner);
        arrived(answer).await;
    }
}

/// A receiver to wait on, unless nothing is pending.
fn wait_slot(inner: &Inner) -> Option<oneshot::Receiver<()>> {
    let mut queue = locked(&inner.queue);
    (queue.saving == Saving::Running).then(|| {
        let (done, saved) = oneshot::channel();
        queue.waiters.push(done);
        saved
    })
}

async fn arrived(saved: Option<oneshot::Receiver<()>>) {
    if let Some(answer) = saved {
        answer.await.ok();
    }
}

fn total_of(loaded: &Loaded) -> Option<u32> {
    u32::try_from(loaded.pages.len())
        .ok()
        .filter(|total| *total > 0)
}

/// Makes `page`, when there is one, the current page and queues it.
fn record(inner: &Arc<Inner>, page: Option<u32>) {
    if let Some(reached) = page {
        inner.current.store(reached, Ordering::Release);
        enqueue(inner, reached);
    }
}

/// Records `page` as pending and starts the task that saves, unless one runs or the reports
/// stopped.
fn enqueue(inner: &Arc<Inner>, page: u32) {
    let start = begin_with(&mut locked(&inner.queue), page);
    if let Some(work) = start {
        inner.runtime.spawn(drain(Arc::clone(inner), work));
    }
}

fn begin_with(queue: &mut Queue, page: u32) -> Option<Work> {
    if queue.top.is_some_and(|top| page <= top) {
        return None;
    }
    queue.top = Some(page);
    queue.pending = Some(queue.pending.map_or(page, |had| had.max(page)));
    begin(queue)
}

/// Takes the work of an idle queue for a new task, and marks it running.
fn begin(queue: &mut Queue) -> Option<Work> {
    (queue.saving == Saving::Idle)
        .then(|| queue.work.take())
        .flatten()
        .inspect(|_| queue.saving = Saving::Running)
}

/// Saves what is pending until nothing is left, then answers the waiters and goes idle.
async fn drain(inner: Arc<Inner>, first: Work) {
    let mut claimed = claim(&inner, first);
    while let Claim::Save(page, work) = claimed {
        claimed = after_save(&inner, work, page).await;
    }
}

/// What a task does next.
enum Claim {
    /// Save this page with this work.
    Save(u32, Work),
    /// Nothing is left: the work went back and the queue is idle (or stopped).
    Done,
}

/// Takes the pending page, or, when there is none, hands the work back and goes idle in the
/// same step, so a page reported meanwhile finds the queue idle and starts a task of its own.
fn claim(inner: &Inner, work: Work) -> Claim {
    claim_from(&mut locked(&inner.queue), work)
}

fn claim_from(queue: &mut Queue, work: Work) -> Claim {
    if let Some(page) = queue.pending.take() {
        return Claim::Save(page, work);
    }
    retire(queue, work, Saving::Idle);
    Claim::Done
}

/// Saves one page; the next claim follows, unless the scope ended.
async fn after_save(inner: &Inner, mut work: Work, page: u32) -> Claim {
    match report(&mut work, page).await {
        Flow::Proceed => claim(inner, work),
        Flow::Stop(_) | Flow::Rescope => {
            retire(&mut locked(&inner.queue), work, Saving::Stopped);
            Claim::Done
        }
    }
}

/// Ends a task: the work goes back, the queue is `saving`, and the waiters are told.
fn retire(queue: &mut Queue, work: Work, saving: Saving) {
    queue.saving = saving;
    queue.work = Some(work);
    queue.pending = None;
    for done in std::mem::take(&mut queue.waiters) {
        done.send(()).ok();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Proceed,
    /// The scope ended; the text is the reason, for the log.
    Stop(&'static str),
    /// The scope changed: the writer is out of date.
    Rescope,
}

/// Saves `page` and, when the chapter now counts as read and the mark was not asked for yet,
/// asks for it. The store is read and written off the async threads. After a change of scope
/// the writer is replaced once and the save is tried again.
async fn report(work: &mut Work, page: u32) -> Flow {
    work.reached.page = page;
    let first = attempt(work).await;
    let flow = replaced(work, first).await;
    stopped(work, flow)
}

/// The outcome after the one new writer a change of scope gets.
async fn replaced(work: &mut Work, flow: Flow) -> Flow {
    if flow != Flow::Rescope {
        return flow;
    }
    if work.scope == WriterScope::Replaced {
        return Flow::Stop("the scope changed again");
    }
    work.scope = WriterScope::Replaced;
    work.marked = Marked::Not;
    work.writer = work.log.begin();
    match attempt(work).await {
        Flow::Rescope => Flow::Stop("the scope changed again"),
        other => other,
    }
}

fn stopped(work: &Work, flow: Flow) -> Flow {
    if let Flow::Stop(reason) = flow {
        log_stop(&work.reached.chapter, reason);
    }
    flow
}

fn log_stop(chapter: &ChapterId, reason: &str) {
    tracing::info!(
        chapter = chapter.as_str(),
        reason,
        "the progress reports stopped"
    );
}

async fn attempt(work: &mut Work) -> Flow {
    let (writer, reached, marked) = (Arc::clone(&work.writer), work.reached.clone(), work.marked);
    let outcome = tokio::task::spawn_blocking(move || persist(&*writer, &reached, marked)).await;
    let (flow, now) = joined(work, outcome);
    work.marked = now.unwrap_or(work.marked);
    flow
}

fn joined(work: &Work, outcome: Result<(Flow, Marked), JoinError>) -> (Flow, Option<Marked>) {
    match outcome {
        Ok((flow, now)) => (flow, Some(now)),
        Err(error) => {
            log_join(&work.reached.chapter, &error);
            (Flow::Stop("the save task ended abnormally"), None)
        }
    }
}

fn log_join(chapter: &ChapterId, error: &JoinError) {
    tracing::warn!(
        chapter = chapter.as_str(),
        %error,
        "the task that saves the progress ended abnormally"
    );
}

fn persist(writer: &dyn ProgressWriter, reached: &Reached, marked: Marked) -> (Flow, Marked) {
    match writer.save(reached) {
        Ok(ReadState::Read) if marked == Marked::Not => mark(writer, reached),
        Ok(_) => (Flow::Proceed, marked),
        Err(failure) => (after(failure, reached), marked),
    }
}

fn mark(writer: &dyn ProgressWriter, reached: &Reached) -> (Flow, Marked) {
    match writer.mark_read(reached) {
        Ok(()) => (Flow::Proceed, Marked::Done),
        Err(failure) => (after(failure, reached), Marked::Not),
    }
}

fn after(failure: ReportFailure, reached: &Reached) -> Flow {
    match failure {
        ReportFailure::Stopped => Flow::Stop("the scope was cancelled"),
        ReportFailure::Superseded => Flow::Rescope,
        ReportFailure::Failed(detail) => unsaved(reached, &detail),
    }
}

/// A failed save is lost when nothing later saves the chapter, so it is a warning.
fn unsaved(reached: &Reached, detail: &str) -> Flow {
    tracing::warn!(
        chapter = reached.chapter.as_str(),
        page = reached.page,
        error = detail,
        "the progress of the chapter was not saved"
    );
    Flow::Proceed
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
