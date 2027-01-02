//! What an opened chapter reports to `progress`.
//!
//! One [`Reporter`] per session. [`Reporter::visible`] only records the page and, when nothing
//! is saving, starts a task that saves it off the screen's path: a report never waits on the
//! store, and an idle session holds no task.
//!
//! What is saved (`READ-C23`): the page the chapter was opened at, only when it has no row; then
//! each move of the reader, forward or back. Of the moves that came while a save ran, the last
//! one is stored, with the furthest of them: a last page or an 80% that came and went counts,
//! also when nothing is reported after it. A save that failed hands that on to the next one.
//! Three pages are not a move: the one the reader is on already, so also the one
//! the chapter was opened at; a page on the way to that one, before it was reached once; and a
//! page past the end. A finished chapter is opened at page 0, so its last page stays until the
//! reader has gone on to another one (`BOOK-C15`). Only an image chapter has pages: a text
//! chapter gets its own with #942 and a document chapter with #759, and until then neither
//! stores one.
//!
//! [`Reporter::finish`] is for the command that goes on to the next chapter (`READ-C29`): the
//! last page, which completes the chapter, then the read mark. It replaces a page that waits,
//! and a page that is reported until both are stored is not saved: it would take the place of
//! the last page.
//!
//! The read mark is asked for at most once per reporter, that is once per opened chapter
//! (`READ-C25`); a change of chapter makes a new reporter and so resets the guard. Dropping the
//! reporter does not stop a save that runs: the task saves what is pending before it ends, which
//! is the final flush. A scope that `progress` cancelled (sign-out) stops the reports with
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

use crate::domain::{
    Loaded, Opened, ProgressLog, ProgressWriter, Reached, ReadState, ReportFailure,
};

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

/// What a task stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    /// The page the chapter was opened at, if it has no row.
    Open(u32),
    /// The page the reader moved to.
    Move(u32),
    /// The end of the chapter: its last page, when it has pages, and the read mark.
    Finish(Option<u32>),
}

/// A job with the furthest page it tells of, when it tells of one.
#[derive(Debug, Clone, Copy)]
struct Task {
    job: Job,
    furthest: Option<u32>,
}

/// Whether the page the chapter was opened at was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    /// The screen still scrolls to it: a page before it was not read.
    Underway,
    Arrived,
}

/// Whether the end of the chapter waits to be stored, which no page may undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    Not,
    Waiting,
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
    /// What is to be stored next: the newest report.
    pending: Option<Job>,
    /// The furthest page reported that no save told of yet.
    furthest: Option<u32>,
    /// The page the reader is on, as far as saves go: it again is not a move.
    place: u32,
    arrival: Arrival,
    ending: Ending,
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
            furthest: None,
            place: work.reached.page,
            arrival: Arrival::Underway,
            ending: Ending::Not,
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
            furthest: loaded.start_page,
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
    /// Starts the reports of `loaded` on `runtime`: the open of a chapter that has pages is
    /// handed to a task at once.
    #[must_use]
    pub fn start(log: &Arc<dyn ProgressLog>, runtime: &Handle, loaded: &Loaded) -> Self {
        let total = total_of(loaded);
        let inner = Arc::new(Inner {
            queue: Mutex::new(Queue::new(work_of(log, loaded, total))),
            current: AtomicU32::new(loaded.start_page),
            last: total.map(|each| each.saturating_sub(1)),
            runtime: runtime.clone(),
        });
        // A chapter with no page count has no page to open at: nothing is stored.
        let open = total.map(|_| Job::Open(loaded.start_page));
        start(&inner, |queue| begin_with(queue, open?));
        Self { inner }
    }

    /// A page became visible. A page past the end of an image chapter is ignored. It returns at
    /// once.
    pub fn visible(&self, page: u32) {
        let within = self.inner.last.is_none_or(|last| page <= last);
        record(&self.inner, within.then_some(page));
    }

    /// The reader goes on to the next chapter: this one is finished. It returns at once, with
    /// the handle that waits until that is stored.
    #[must_use]
    pub fn finish(&self) -> Flusher {
        start(&self.inner, |queue| end(queue, self.inner.last));
        self.flusher()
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

/// Makes `page`, when there is one, the current page and queues it when it is a move.
fn record(inner: &Arc<Inner>, page: Option<u32>) {
    if let Some(reached) = page {
        inner.current.store(reached, Ordering::Release);
        start(inner, |queue| step(queue, reached, inner.last));
    }
}

/// The reader is on `page`. Only a chapter with a page count (`last`) has pages to save.
fn step(queue: &mut Queue, page: u32, last: Option<u32>) -> Option<Work> {
    let job = moved(queue, page).filter(|_| last.is_some())?;
    queue.furthest = queue.furthest.max(Some(page));
    begin_with(queue, job)
}

/// The save that `page` asks for; none when it is not a move of the reader.
fn moved(queue: &mut Queue, page: u32) -> Option<Job> {
    if queue.arrival == Arrival::Underway && page < queue.place {
        return None;
    }
    queue.arrival = Arrival::Arrived;
    let before = std::mem::replace(&mut queue.place, page);
    (before != page && queue.ending == Ending::Not).then_some(Job::Move(page))
}

/// Changes the queue in one step and starts the task that saves with the work it gives.
fn start(inner: &Arc<Inner>, change: impl FnOnce(&mut Queue) -> Option<Work>) {
    let taken = change(&mut locked(&inner.queue));
    if let Some(work) = taken {
        inner.runtime.spawn(drain(Arc::clone(inner), work));
    }
}

/// Starts the end of the chapter: until it is stored no page is saved.
fn end(queue: &mut Queue, last: Option<u32>) -> Option<Work> {
    queue.ending = Ending::Waiting;
    begin_with(queue, Job::Finish(last))
}

/// The newest report replaces the one that waits: the newest save wins. It starts a task unless
/// one runs or the reports stopped.
fn begin_with(queue: &mut Queue, job: Job) -> Option<Work> {
    queue.pending = Some(job);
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
    while let Claim::Save(task, work) = claimed {
        claimed = after_save(&inner, work, task).await;
    }
}

/// What a task does next.
enum Claim {
    /// Store this with this work.
    Save(Task, Work),
    /// Nothing is left: the work went back and the queue is idle (or stopped).
    Done,
}

/// Takes what is pending, or, when there is none, hands the work back and goes idle in the
/// same step, so a page reported meanwhile finds the queue idle and starts a task of its own.
fn claim(inner: &Inner, work: Work) -> Claim {
    claim_from(&mut locked(&inner.queue), work)
}

fn claim_from(queue: &mut Queue, work: Work) -> Claim {
    if let Some(job) = queue.pending.take() {
        let furthest = queue.furthest.take();
        return Claim::Save(Task { job, furthest }, work);
    }
    retire(queue, work, Saving::Idle);
    Claim::Done
}

/// Stores one report; the next claim follows, unless the scope ended.
async fn after_save(inner: &Inner, mut work: Work, task: Task) -> Claim {
    match report(&mut work, task).await {
        Flow::Proceed => claim(inner, work),
        Flow::Missed => {
            hand_on(&mut locked(&inner.queue), task);
            claim(inner, work)
        }
        Flow::Stop(_) | Flow::Rescope => {
            retire(&mut locked(&inner.queue), work, Saving::Stopped);
            Claim::Done
        }
    }
}

/// The store failed: what the reader reached is told by the next save.
fn hand_on(queue: &mut Queue, task: Task) {
    let missed = match task.job {
        Job::Open(_) => None,
        Job::Move(page) => Some(page),
        Job::Finish(last) => last,
    };
    queue.furthest = queue.furthest.max(task.furthest).max(missed);
}

/// Ends a task: the work goes back, the queue is `saving`, and the waiters are told.
fn retire(queue: &mut Queue, work: Work, saving: Saving) {
    queue.saving = saving;
    queue.work = Some(work);
    queue.pending = None;
    queue.ending = Ending::Not;
    for done in std::mem::take(&mut queue.waiters) {
        done.send(()).ok();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    Proceed,
    /// The store failed; a later save may succeed.
    Missed,
    /// The scope ended; the text is the reason, for the log.
    Stop(&'static str),
    /// The scope changed: the writer is out of date.
    Rescope,
}

/// Stores `job` and, when the chapter now counts as read and the mark was not asked for yet,
/// asks for it. The store is read and written off the async threads. After a change of scope
/// the writer is replaced once and the save is tried again.
async fn report(work: &mut Work, task: Task) -> Flow {
    let first = attempt(work, task).await;
    let flow = replaced(work, (first, task)).await;
    stopped(work, flow)
}

/// The outcome after the one new writer a change of scope gets.
async fn replaced(work: &mut Work, (flow, task): (Flow, Task)) -> Flow {
    if flow != Flow::Rescope {
        return flow;
    }
    if work.scope == WriterScope::Replaced {
        return Flow::Stop("the scope changed again");
    }
    work.scope = WriterScope::Replaced;
    work.marked = Marked::Not;
    work.writer = work.log.begin();
    match attempt(work, task).await {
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

async fn attempt(work: &mut Work, Task { job, furthest }: Task) -> Flow {
    let (writer, marked) = (Arc::clone(&work.writer), work.marked);
    let page = page_of(job).unwrap_or(work.reached.page);
    let reached = Reached {
        page,
        furthest: furthest.unwrap_or(page).max(page),
        ..work.reached.clone()
    };
    let store = move || persist(&*writer, &reached, (job, marked));
    let outcome = tokio::task::spawn_blocking(store).await;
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

/// The page that `job` stores; none for the end of a chapter that has no pages.
const fn page_of(job: Job) -> Option<u32> {
    match job {
        Job::Open(page) | Job::Move(page) => Some(page),
        Job::Finish(last) => last,
    }
}

/// Stores the page of `job` and says whether the chapter is read now.
fn stored(
    writer: &dyn ProgressWriter,
    reached: &Reached,
    job: Job,
) -> Result<ReadState, ReportFailure> {
    match job {
        Job::Open(_) => writer.open(reached).map(read_by_opening),
        Job::Move(_) | Job::Finish(Some(_)) => writer.save(reached),
        Job::Finish(None) => Ok(ReadState::Read),
    }
}

/// Opening a chapter that has a row stores nothing, also no read mark.
const fn read_by_opening(opened: Opened) -> ReadState {
    match opened {
        Opened::First(read) => read,
        Opened::Again => ReadState::Unread,
    }
}

fn persist(
    writer: &dyn ProgressWriter,
    reached: &Reached,
    (job, marked): (Job, Marked),
) -> (Flow, Marked) {
    match stored(writer, reached, job) {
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
    Flow::Missed
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
