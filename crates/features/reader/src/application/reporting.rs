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
//! the chapter was opened at; a page on the way to that one, before it was reached; and a page past
//! the end. The page just before the opening one counts as reached, for a screen that stops there
//! (as the website does), and is not saved itself. A finished chapter is opened at page 0, so its last page stays until the
//! reader has gone on to another one (`BOOK-C15`). A document chapter gets its pages with #759, and until then
//! stores none.
//!
//! Showing the page of an image chapter that has only one is its end, so it is saved unless the
//! row is completed: no move would ever say so.
//!
//! A text chapter reports what is on the screen ([`Reporter::seen`]), which [`TextPosition`]
//! turns into a page and a [`TextReach`]. The first report that gets to the opening page is
//! where the screen put the chapter, not a move, whatever page it comes to: a screen may go a
//! little past the place it was given, and saving that would move the chapter on at each open.
//! After it, only a report with another place at the top is a move: a rotation or another font
//! shows more or less below the same top, which nobody scrolled to. A move is saved when it
//! comes to another page than the one saved, or to more read than any save told of, so that
//! what the first screen already showed goes with it, and 80% or the end reached without
//! leaving a page count. A screen that has the whole text on it, the first one or a later one,
//! has read it to its end, moved or not. Read and completed come from the reach, never from
//! the number of the page.
//!
//! [`Reporter::finish`] is for the command that goes on to the next chapter (`READ-C29`): the
//! last page, which completes the chapter, then the read mark. It replaces a page that waits,
//! and a page that is reported until both are stored is not saved: it would take the place of
//! the last page.
//!
//! The read mark is asked for at most once per reporter, that is once per opened chapter
//! (`READ-C25`); a new session makes a new reporter and so resets the guard. Dropping the
//! reporter does not stop a save that runs: the task saves what is pending before it ends, which
//! is the final flush. A save that failed is tried once more then, and at each
//! [`Reporter::flusher`], unless a later one took its place. A scope that `progress` cancelled (sign-out) stops the reports with
//! nothing stored; a scope that changed (a guest signed in) gets one new writer under the new
//! scope. What the new user has of the chapter is not replaced: the report is stored when they have
//! no row, and the reports go on; else they stop. A second change stops them.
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
    Body, ContentType, Fit, Loaded, Opened, Place, ProgressLog, ProgressWriter, Reached, ReadState,
    ReportFailure, Seen, TextPosition, TextReach,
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
    /// The page of a chapter that was shown to its end without a move: the only page of an image
    /// chapter, the last one of a text that fits on the screen.
    Show(u32),
    /// The end of the chapter: its last page, when it has pages, and the read mark.
    Finish(Option<u32>),
}

/// A job with the furthest page it tells of, when it tells of one.
#[derive(Debug, Clone, Copy)]
struct Task {
    job: Job,
    furthest: Option<u32>,
    /// The most of a text chapter it tells of.
    reach: TextReach,
}

/// Whether the page the chapter was opened at was reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrival {
    /// The screen still scrolls to it: a page before it was not read.
    Underway,
    /// The page before it was reached: it is the next page then, and still not a move.
    Near,
    Arrived,
}

/// A move of the object the screen of a text chapter did not arrive at yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Jump {
    /// The chapter was not moved.
    Not,
    /// It was, from where this place was at the top; none while the screen reported nothing.
    From(Option<Place>),
}

/// Whether the user moved in the chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum User {
    /// The chapter is as it was shown.
    Still,
    /// The user moved, scrolled or left.
    Moved,
}

/// Whether the end of the chapter waits to be stored, which no page may undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    Not,
    Waiting,
}

/// Whether what the store refused is tried once more when nothing else is left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Retry {
    Not,
    Wanted,
}

/// How the end of a chapter was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Finished {
    /// It is stored.
    Stored,
    /// The store failed: it is not stored, and another call may store it.
    Failed,
    /// There is nothing to store: no chapter is open, it is a document, or its user is gone and
    /// the one there is now has a row of their own.
    Nothing,
}

/// Whether the writer was already replaced after a change of scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WriterScope {
    First,
    /// The writer is the new user's, and nothing is stored with it yet.
    Arriving,
    /// The row of the chapter is the one this session started for the new user.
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
    /// The most of a text chapter reported that no save told of yet.
    reach: TextReach,
    /// The most of a text chapter that a move told of.
    told: TextReach,
    /// The place at the top of the screen of a text chapter, as last reported.
    top: Option<Place>,
    /// The page the reader is on, as far as saves go: it again is not a move.
    place: u32,
    /// The page the chapter was opened at.
    opened_at: u32,
    arrival: Arrival,
    jump: Jump,
    /// Whether the user did something with the chapter: nothing moves it from then on.
    user: User,
    ending: Ending,
    /// The last save of a move, which is made again when it was held back.
    last: Option<Task>,
    /// What the store refused last, until something else is to be stored.
    missed: Option<Job>,
    retry: Retry,
    saving: Saving,
    /// Answered when everything pending is saved.
    waiters: Vec<oneshot::Sender<()>>,
    /// Answered when the end of the chapter is stored, or is not.
    finishing: Vec<oneshot::Sender<Finished>>,
    /// Held by the task that saves; back here when it is done.
    work: Option<Work>,
}

#[derive(Debug)]
struct Inner {
    queue: Mutex<Queue>,
    current: AtomicU32,
    /// The last page index; none for a chapter whose pages are not counted.
    last: Option<u32>,
    /// What finishing the chapter stores; none for a document, which is not shown yet (#759).
    end: Option<Job>,
    /// The words of a text chapter, which reads what is on the screen; none for the others.
    text: Option<Arc<TextPosition>>,
    runtime: Handle,
}

impl Queue {
    const fn new(work: Work) -> Self {
        Self {
            pending: None,
            furthest: None,
            reach: TextReach::Partly,
            told: TextReach::Partly,
            top: None,
            place: work.reached.page,
            opened_at: work.reached.page,
            arrival: Arrival::Underway,
            jump: Jump::Not,
            user: User::Still,
            ending: Ending::Not,
            last: None,
            missed: None,
            retry: Retry::Not,
            saving: Saving::Idle,
            waiters: Vec::new(),
            finishing: Vec::new(),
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
            reach: TextReach::Partly,
            source: loaded.source,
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
        let last = total.map(|each| each.saturating_sub(1));
        let inner = Arc::new(Inner {
            queue: Mutex::new(Queue::new(work_of(log, loaded, total))),
            current: AtomicU32::new(loaded.start_page),
            last,
            end: end_of(loaded.content_type, last),
            text: text_of(loaded),
            runtime: runtime.clone(),
        });
        // A chapter with no page count has no page to open at: nothing is stored.
        let open = total.map(|_| Job::Open(loaded.start_page));
        start(&inner, |queue| begin_with(queue, open?));
        Self { inner }
    }

    /// A page became visible. A page past the end of an image chapter is ignored, and so is any
    /// page of a text chapter. It returns at once.
    pub fn visible(&self, page: u32) {
        let within = self.inner.last.is_none_or(|last| page <= last);
        let paged = self.inner.text.is_none();
        record(&self.inner, (paged && within).then_some(page));
    }

    /// The screen of a text chapter shows the text from `first`, at its top, to `last`, at its
    /// bottom. A place past the end is ignored, and so is a report of another type of chapter.
    /// It returns at once.
    pub fn seen(&self, first: Place, last: Place) {
        let text = self.inner.text.as_ref();
        let seen = text.and_then(|each| each.seen(first, last));
        take_in(&self.inner, seen.map(|each| (first, each)));
    }

    /// The reader goes on to the next chapter: this one is finished. It returns at once, with
    /// the handle that waits until that is stored.
    #[must_use]
    pub fn finish(&self) -> Finishing {
        let (done, answer) = oneshot::channel();
        start(&self.inner, |queue| end(queue, self.inner.end, done));
        Finishing { answer }
    }

    /// Whether the user moved in the chapter.
    #[must_use]
    pub fn user(&self) -> User {
        locked(&self.inner.queue).user
    }

    /// The user scrolled or left the chapter, whatever page is on the screen.
    pub fn touch(&self) {
        locked(&self.inner.queue).user = User::Moved;
    }

    /// The chapter is shown at `page` instead, which is no move: a newer position of another
    /// device. The screen of a text chapter reports its place there once more; that of an image
    /// chapter reports only the moves after it.
    pub fn moved_to(&self, page: u32) {
        let arrival = arrival_after_a_jump(self.inner.text.as_deref());
        move_to(&mut locked(&self.inner.queue), page, arrival);
        self.inner.current.store(page, Ordering::Release);
    }

    /// A move was held back while the reader had a position of the server to see, and it has
    /// seen it now: where the user is then is saved. Nothing for a user who did not move, as one
    /// the chapter was just moved.
    pub fn save_held(&self) {
        start(&self.inner, make_again);
    }

    /// The page the reader is on.
    #[must_use]
    pub fn page(&self) -> u32 {
        self.inner.current.load(Ordering::Acquire)
    }

    /// A handle that waits until everything reported so far is saved. A save that failed before
    /// is tried once more.
    #[must_use]
    pub fn flusher(&self) -> Flusher {
        start(&self.inner, try_again);
        Flusher {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl Drop for Reporter {
    fn drop(&mut self) {
        start(&self.inner, try_again);
    }
}

/// Waits for the end of a chapter to be stored.
#[derive(Debug)]
pub struct Finishing {
    answer: oneshot::Receiver<Finished>,
}

impl Finishing {
    /// Returns when the end of the chapter is stored, or is known not to be.
    pub async fn wait(self) -> Finished {
        self.answer.await.unwrap_or(Finished::Failed)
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

/// The text chapter that reports what is on the screen: none when it has no document, which is
/// then not shown.
fn text_of(loaded: &Loaded) -> Option<Arc<TextPosition>> {
    match &loaded.body {
        Body::Text(text) if text.document.is_ok() => Some(Arc::clone(&text.position)),
        Body::Text(_) | Body::Pages | Body::Document { .. } => None,
    }
}

fn total_of(loaded: &Loaded) -> Option<u32> {
    u32::try_from(loaded.pages.len())
        .ok()
        .filter(|total| *total > 0)
}

/// What finishing a chapter stores: nothing for a document.
const fn end_of(content: ContentType, last: Option<u32>) -> Option<Job> {
    match content {
        ContentType::Image | ContentType::Text => Some(Job::Finish(last)),
        ContentType::Document => None,
    }
}

/// The screen of a text chapter is yet to arrive where it was moved to.
fn arrival_after_a_jump(text: Option<&TextPosition>) -> Arrival {
    text.map_or(Arrival::Arrived, |_| Arrival::Underway)
}

/// Makes `page` the one the chapter is shown at; see [`Reporter::moved_to`].
const fn move_to(queue: &mut Queue, page: u32, arrival: Arrival) {
    queue.place = page;
    queue.opened_at = page;
    queue.jump = Jump::From(queue.top.take());
    queue.told = TextReach::Partly;
    queue.arrival = arrival;
}

/// Makes `page`, when there is one, the current page and queues it when it is a move.
fn record(inner: &Arc<Inner>, page: Option<u32>) {
    if let Some(reached) = page {
        start(inner, |queue| step(inner, queue, reached));
    }
}

/// The screen shows `page`. A page on the way to the opening one is not where the reader is.
/// Only a chapter with a page count has pages to save.
fn step(inner: &Inner, queue: &mut Queue, page: u32) -> Option<Work> {
    if queue.arrival == Arrival::Underway && page.saturating_add(1) < queue.opened_at {
        return None;
    }
    inner.current.store(page, Ordering::Release);
    let job = moved(queue, page, inner.last).filter(|_| inner.last.is_some())?;
    note_move(queue, job);
    queue.furthest = queue.furthest.max(Some(page));
    begin_with(queue, job)
}

/// A move of an image chapter is the user's.
const fn note_move(queue: &mut Queue, job: Job) {
    if matches!(job, Job::Move(_)) {
        queue.user = User::Moved;
    }
}

/// So is a scroll of a text chapter.
fn note_scroll(queue: &mut Queue, top: Top) {
    if top == Top::Scrolled {
        queue.user = User::Moved;
    }
}

/// Takes in what the screen shows, when it stands for something: the place at its top and
/// what it comes to.
fn take_in(inner: &Arc<Inner>, seen: Option<(Place, Seen)>) {
    if let Some(each) = seen {
        start(inner, |queue| glance(inner, queue, each));
    }
}

/// The screen of a text chapter shows `seen` below `top`; see the module.
fn glance(inner: &Inner, queue: &mut Queue, (top, seen): (Place, Seen)) -> Option<Work> {
    if queue.arrival == Arrival::Underway {
        on_the_way(queue, top, seen.page)?;
    }
    inner.current.store(seen.page, Ordering::Release);
    let before = queue.top.replace(top);
    let job = if queue.arrival == Arrival::Underway {
        arrive(queue, seen)
    } else {
        let scroll = top_of(before, top);
        note_scroll(queue, scroll);
        read_on(queue, seen, scroll)
    };
    told(queue, job, seen).and_then(|job| begin_with(queue, job))
}

/// A report while the screen is not known to be where the chapter opens: `None` when it is the
/// screen on its way there. After a move of the object, what the user does wins: a scroll that
/// was running kept the screen from going, and they read on where they are. It is theirs when
/// they are known to have scrolled, or when it is from before the new place and its top is
/// another one than it was.
fn on_the_way(queue: &mut Queue, top: Place, page: u32) -> Option<()> {
    if queue.user == User::Moved && queue.jump != Jump::Not {
        queue.arrival = Arrival::Arrived;
        return Some(());
    }
    if page.saturating_add(1) >= queue.opened_at {
        return Some(());
    }
    let Jump::From(before) = queue.jump else {
        return None;
    };
    if before.is_none_or(|before| before == top) {
        // The first place reported is where the screen still is.
        queue.jump = Jump::From(Some(top));
        return None;
    }
    queue.user = User::Moved;
    queue.arrival = Arrival::Arrived;
    Some(())
}

/// The first screen of a text chapter: only a text that is all on it was read.
const fn arrive(queue: &mut Queue, seen: Seen) -> Option<Job> {
    queue.arrival = Arrival::Arrived;
    match seen.fit {
        Fit::Whole => Some(Job::Show(seen.page)),
        Fit::Part => None,
    }
}

/// Whether the top of the screen is where it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Top {
    Same,
    Scrolled,
}

fn top_of(before: Option<Place>, now: Place) -> Top {
    if before == Some(now) {
        Top::Same
    } else {
        Top::Scrolled
    }
}

/// The save a later screen of a text chapter asks for, when the reader scrolled to it or the
/// whole text is on it: another page than the one saved, or more read than was told.
fn read_on(queue: &Queue, seen: Seen, top: Top) -> Option<Job> {
    let counts = top == Top::Scrolled || seen.fit == Fit::Whole;
    let further = seen.page != queue.place || seen.reach > queue.told;
    (counts && further).then_some(Job::Move(seen.page))
}

/// Notes what the save of `job` tells; none while the end of the chapter waits to be stored.
fn told(queue: &mut Queue, job: Option<Job>, seen: Seen) -> Option<Job> {
    let job = job?;
    queue.place = seen.page;
    queue.told = queue.told.max(seen.reach);
    if queue.ending == Ending::Waiting {
        return None;
    }
    queue.furthest = queue.furthest.max(Some(seen.page));
    queue.reach = queue.reach.max(seen.reach);
    Some(job)
}

/// The save that `page` asks for; none when it is not a move of the reader.
fn moved(queue: &mut Queue, page: u32, last: Option<u32>) -> Option<Job> {
    let now = arrival_at(queue, page);
    let arrival = std::mem::replace(&mut queue.arrival, now);
    let before = std::mem::replace(&mut queue.place, page);
    let job = match arrival {
        Arrival::Underway if last == Some(0) => Some(Job::Show(0)),
        // The first page shown is the opening one or the one before it, when it is not past it.
        Arrival::Underway => (page > queue.opened_at).then_some(Job::Move(page)),
        Arrival::Near if page == queue.opened_at => None,
        Arrival::Near | Arrival::Arrived => (before != page).then_some(Job::Move(page)),
    };
    job.filter(|_| queue.ending == Ending::Not)
}

/// How far the screen is when it shows `page`, one before the opening page at the lowest.
const fn arrival_at(queue: &Queue, page: u32) -> Arrival {
    match queue.arrival {
        Arrival::Underway | Arrival::Near if page.saturating_add(1) == queue.opened_at => {
            Arrival::Near
        }
        _ => Arrival::Arrived,
    }
}

/// Changes the queue in one step and starts the task that saves with the work it gives.
fn start(inner: &Arc<Inner>, change: impl FnOnce(&mut Queue) -> Option<Work>) {
    let taken = change(&mut locked(&inner.queue));
    if let Some(work) = taken {
        inner.runtime.spawn(drain(Arc::clone(inner), work));
    }
}

/// Starts the end of the chapter: until it is stored no page is saved.
fn end(queue: &mut Queue, job: Option<Job>, done: oneshot::Sender<Finished>) -> Option<Work> {
    let Some(job) = job.filter(|_| queue.saving != Saving::Stopped) else {
        done.send(Finished::Nothing).ok();
        return None;
    };
    queue.finishing.push(done);
    queue.user = User::Moved;
    queue.ending = Ending::Waiting;
    begin_with(queue, job)
}

/// Tries what the store refused once more: now, or after the save that runs.
fn try_again(queue: &mut Queue) -> Option<Work> {
    if queue.saving == Saving::Running {
        queue.retry = Retry::Wanted;
        return None;
    }
    queue.pending = Some(queue.missed.take()?);
    begin(queue)
}

/// The newest report replaces the one that waits: the newest save wins. It starts a task unless
/// one runs or the reports stopped.
fn begin_with(queue: &mut Queue, job: Job) -> Option<Work> {
    queue.pending = Some(job);
    queue.missed = None;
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

/// Queues the last save of a move once more, unless a newer one waits, which is made after the
/// reader saw the server's position anyway.
fn make_again(queue: &mut Queue) -> Option<Work> {
    let moved = queue.user == User::Moved && queue.saving != Saving::Stopped;
    let last = queue.last.filter(|_| moved && queue.pending.is_none())?;
    queue.furthest = queue.furthest.max(last.furthest);
    queue.reach = queue.reach.max(last.reach);
    begin_with(queue, last.job)
}

/// Takes what is pending, or, when there is none, hands the work back and goes idle in the
/// same step, so a page reported meanwhile finds the queue idle and starts a task of its own.
fn claim(inner: &Inner, work: Work) -> Claim {
    claim_from(&mut locked(&inner.queue), work)
}

fn claim_from(queue: &mut Queue, work: Work) -> Claim {
    if let Some(job) = queue.pending.take().or_else(|| wanted_again(queue)) {
        let task = Task {
            job,
            furthest: queue.furthest.take(),
            reach: std::mem::take(&mut queue.reach),
        };
        remember(queue, task);
        return Claim::Save(task, work);
    }
    retire(queue, work, Saving::Idle);
    Claim::Done
}

/// Keeps a save of a move: the opening page is none.
const fn remember(queue: &mut Queue, task: Task) {
    if !matches!(task.job, Job::Open(_)) {
        queue.last = Some(task);
    }
}

/// What the store refused, when it is to be tried once more.
fn wanted_again(queue: &mut Queue) -> Option<Job> {
    (std::mem::replace(&mut queue.retry, Retry::Not) == Retry::Wanted)
        .then(|| queue.missed.take())
        .flatten()
}

/// Stores one report; the next claim follows, unless the scope ended.
async fn after_save(inner: &Inner, mut work: Work, task: Task) -> Claim {
    let flow = report(&mut work, task).await;
    let mut queue = locked(&inner.queue);
    answer_finishing(&mut queue, (flow, task.job));
    match flow {
        Flow::Proceed => claim_from(&mut queue, work),
        Flow::Missed => {
            hand_on(&mut queue, task);
            claim_from(&mut queue, work)
        }
        Flow::Stop(_) | Flow::Broken | Flow::Rescope => {
            retire(&mut queue, work, Saving::Stopped);
            Claim::Done
        }
    }
}

/// Says how the end of the chapter was taken, when `job` was it or nothing is stored any more.
fn answer_finishing(queue: &mut Queue, (flow, job): (Flow, Job)) {
    let taken = match (flow, job) {
        (Flow::Stop(_) | Flow::Rescope, _) => Finished::Nothing,
        (Flow::Broken, _) | (Flow::Missed, Job::Finish(_)) => Finished::Failed,
        (Flow::Proceed, Job::Finish(_)) => Finished::Stored,
        _ => return,
    };
    for done in std::mem::take(&mut queue.finishing) {
        done.send(taken).ok();
    }
}

/// The store failed: what the reader reached is told by the next save, which is this one again
/// when nothing else comes and a flush or the close asks for it.
fn hand_on(queue: &mut Queue, task: Task) {
    let missed = match task.job {
        Job::Open(_) => None,
        Job::Move(page) | Job::Show(page) => Some(page),
        Job::Finish(last) => last,
    };
    queue.reach = queue.reach.max(task.reach);
    queue.furthest = queue.furthest.max(task.furthest).max(missed);
    queue.missed = queue.pending.is_none().then_some(task.job);
}

/// Ends a task: the work goes back, the queue is `saving`, and the waiters are told.
fn retire(queue: &mut Queue, work: Work, saving: Saving) {
    queue.saving = saving;
    queue.work = Some(work);
    queue.pending = None;
    queue.ending = Ending::Not;
    queue.retry = Retry::Not;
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
    /// The task that saves ended abnormally: nothing is known to be stored.
    Broken,
    /// The scope changed: the writer is out of date.
    Rescope,
}

/// Stores `job` and, when the chapter now counts as read and the mark was not asked for yet,
/// asks for it. The store is read and written off the async threads. After a change of scope
/// the writer is replaced once and the report is stored if the new user has no row.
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
    if work.scope != WriterScope::First {
        return Flow::Stop("the scope changed again");
    }
    work.scope = WriterScope::Arriving;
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

async fn attempt(work: &mut Work, task: Task) -> Flow {
    let Task { job, furthest, .. } = task;
    let (writer, marked) = (Arc::clone(&work.writer), work.marked);
    let page = page_of(job).unwrap_or(work.reached.page);
    let reached = Reached {
        page,
        furthest: furthest.unwrap_or(page).max(page),
        reach: reach_of(task),
        ..work.reached.clone()
    };
    let asked = Asked {
        job,
        marked,
        scope: work.scope,
    };
    let store = move || persist(&*writer, &reached, asked);
    let outcome = tokio::task::spawn_blocking(store).await;
    joined(work, outcome)
}

fn joined(work: &mut Work, outcome: Result<(Flow, Asked), JoinError>) -> Flow {
    match outcome {
        Ok((flow, now)) => {
            work.marked = now.marked;
            work.scope = now.scope;
            flow
        }
        Err(error) => {
            log_join(&work.reached.chapter, &error);
            Flow::Broken
        }
    }
}

/// A job for one writer, and how far this session is with it.
#[derive(Debug, Clone, Copy)]
struct Asked {
    job: Job,
    marked: Marked,
    scope: WriterScope,
}

fn log_join(chapter: &ChapterId, error: &JoinError) {
    tracing::warn!(
        chapter = chapter.as_str(),
        %error,
        "the task that saves the progress ended abnormally"
    );
}

/// How much of a text chapter the save tells of: all of it when the chapter is finished.
const fn reach_of(task: Task) -> TextReach {
    match task.job {
        Job::Finish(_) => TextReach::End,
        Job::Open(_) | Job::Move(_) | Job::Show(_) => task.reach,
    }
}

/// The page that `job` stores; none for the end of a chapter that has no pages.
const fn page_of(job: Job) -> Option<u32> {
    match job {
        Job::Open(page) | Job::Move(page) | Job::Show(page) => Some(page),
        Job::Finish(last) => last,
    }
}

/// Stores the page of the job. The row of a user who was not there when the chapter was opened
/// is never replaced, whatever the job.
fn stored(
    writer: &dyn ProgressWriter,
    reached: &Reached,
    (job, scope): (Job, WriterScope),
) -> Result<Opened, ReportFailure> {
    match (job, scope) {
        (Job::Finish(None), _) => Ok(Opened::First(ReadState::Read)),
        (_, WriterScope::Arriving) => writer.take_over(reached),
        (Job::Open(_), _) => writer.open(reached),
        (Job::Show(_), _) => writer.show_only(reached),
        (Job::Move(_) | Job::Finish(Some(_)), _) => writer.save(reached).map(Opened::First),
    }
}

fn persist(writer: &dyn ProgressWriter, reached: &Reached, asked: Asked) -> (Flow, Asked) {
    match stored(writer, reached, (asked.job, asked.scope)) {
        Ok(Opened::First(read)) => marked(writer, reached, (settled(asked), read)),
        Ok(Opened::Again) if asked.scope == WriterScope::Arriving => {
            (Flow::Stop("the new user has progress of their own"), asked)
        }
        // Opening a chapter that has a row stores nothing, also no read mark.
        Ok(Opened::Again) => (Flow::Proceed, asked),
        Err(failure) => (after(failure, reached), asked),
    }
}

/// The row is this session's now.
const fn settled(asked: Asked) -> Asked {
    let scope = match asked.scope {
        WriterScope::Arriving => WriterScope::Replaced,
        same => same,
    };
    Asked { scope, ..asked }
}

/// Asks for the read mark when the chapter is read and it was not asked for yet.
fn marked(
    writer: &dyn ProgressWriter,
    reached: &Reached,
    (asked, read): (Asked, ReadState),
) -> (Flow, Asked) {
    if read == ReadState::Unread || asked.marked == Marked::Done {
        return (Flow::Proceed, asked);
    }
    match writer.mark_read(reached) {
        Ok(()) => (
            Flow::Proceed,
            Asked {
                marked: Marked::Done,
                ..asked
            },
        ),
        Err(failure) => (after(failure, reached), asked),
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
