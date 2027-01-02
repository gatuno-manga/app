//! The file transfer: the queue of the records run against the server and the disk.
//!
//! The engine owns the orchestration of the downloads (`#331` decision 3): which chapter runs,
//! when planning stops for want of the server, and what a cancel drops. A chapter takes a slot,
//! plans itself from its manifest, transfers its files one after the other and reports what
//! happened to [`Downloads`], which holds the state machine. It runs while the process is alive;
//! keeping it alive with the app closed is #569.
//!
//! The lints of the workspace allow one block in a function and none in a method, so the loop is
//! a free function over a [`Run`].

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use gatuno_core::{ChapterId, RequestScope};
use tokio::sync::{Notify, RwLock, Semaphore, watch};
use tokio::task::{self, AbortHandle, JoinError, JoinSet};
use tokio::time::Instant;

use crate::application::downloads::Downloads;
use crate::application::ended::Ended;
use crate::application::hold::{Closed, Hold};
use crate::application::operations::{Cancelled, Operations};
use crate::application::pauses::reach;
use crate::application::task::Task;
use crate::application::watch::Watch;
use crate::domain::{
    DownloadError, Event, Failure, Files, Kinds, Limits, Link, Manifests, Network, Policy,
    PolicyWatch, Reach, ReachWatch, Record, ScopeWatch, Scopes, Sink, State, Work,
};

/// What the engine works through.
#[derive(Debug, Clone)]
pub struct Gear {
    /// The manifests of the chapters.
    pub manifests: Arc<dyn Manifests>,
    /// The files of the server.
    pub network: Arc<dyn Network>,
    /// Where files are written.
    pub sink: Arc<dyn Sink>,
    /// Whether the server answers (#377).
    pub reach: Arc<dyn Reach>,
    /// The scope of the session.
    pub scopes: Arc<dyn Scopes>,
    /// The download rules and the network (#466).
    pub policy: Arc<dyn Policy>,
    /// The book type of a chapter.
    pub kinds: Arc<dyn Kinds>,
}

/// What a chapter's task needs, shared by all of them.
#[derive(Debug)]
pub(super) struct Shared {
    pub(super) downloads: Arc<Downloads>,
    pub(super) gear: Gear,
    pub(super) limits: Limits,
    pub(super) planning: Semaphore,
    /// Until when the server wants no request (#945).
    pub(super) hold: Hold,
    /// The bytes the files in transfer declared, so that the free-space floor holds across the
    /// chapters running and not for each file alone.
    pub(super) reserved: AtomicU64,
    /// Read by each file that is getting its final name, which goes on when its transfer is
    /// stopped; a run ends once it can write it.
    pub(super) finishing: Arc<RwLock<()>>,
}

impl Shared {
    pub(super) fn files(&self) -> &dyn Files {
        &*self.downloads.ports.files
    }

    /// Whether the queue has chapters and every one of them is held.
    fn is_all_held(&self) -> bool {
        let queue = self.downloads.queue().unwrap_or_default();
        let work = Work::of(queue.into_iter().map(|record| record.state));
        matches!(work, Work::HeldByConnection | Work::HeldByNetwork)
    }
}

/// The file transfer of the downloads.
///
/// [`Engine::run`] runs the queue until [`Engine::cancel`] stops it for a scope. `cancel` is the
/// contract: the sign-out and the server change call it, and the transfers in flight are dropped.
/// The bytes a large file has by then stay for the next run (#897); the other temporary files go.
/// A write that comes after the session ended is refused whether or not `cancel` was called, and a
/// run notices a session that is over at its next wake-up, but nothing wakes it for that, so a
/// caller must not rely on it. The records stay as they were; the next
/// [`Engine::run`] reconciles them (a running chapter is planned again) before it starts.
///
/// One run at a time: a second [`Engine::run`] while one is live is [`AlreadyRunning`], because
/// its reconcile would reset the running records of the first.
/// After a [`Engine::cancel`], wait for the first run to return before starting the next.
#[derive(Debug)]
pub struct Engine {
    pub(super) shared: Arc<Shared>,
    operations: Arc<Operations>,
    live: Arc<Live>,
}

/// A run was asked for while another one is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the engine is already running")]
pub struct AlreadyRunning;

/// Whether a run is live, and who waits for it to end.
#[derive(Debug, Default)]
struct Live {
    flag: AtomicBool,
    freed: Notify,
}

/// Waits for the end of the run when one is live, and says whether it did.
async fn waited(live: &Live) -> bool {
    // Registered before the flag is read, so an end in between is not missed.
    let mut freed = std::pin::pin!(live.freed.notified());
    freed.as_mut().enable();
    let running = live.flag.load(Ordering::SeqCst);
    if running {
        freed.await;
    }
    running
}

/// Returns when no run is live.
async fn until_free(live: &Live) {
    while waited(live).await {}
}

/// The claim on being the one run; dropping it frees the engine for the next.
struct Exclusive {
    live: Arc<Live>,
    downloads: Arc<Downloads>,
}

impl Exclusive {
    fn take(live: &Arc<Live>, downloads: &Arc<Downloads>) -> Option<Self> {
        let free = live
            .flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst);
        free.ok().map(|_| Self {
            live: Arc::clone(live),
            downloads: Arc::clone(downloads),
        })
    }
}

impl Drop for Exclusive {
    fn drop(&mut self) {
        self.downloads.counting.rest();
        self.live.flag.store(false, Ordering::SeqCst);
        self.live.freed.notify_waiters();
    }
}

impl Engine {
    /// The engine over `downloads`, the ports it works through and its limits.
    #[must_use]
    pub fn new(downloads: Arc<Downloads>, gear: Gear, limits: Limits) -> Self {
        let planning = Semaphore::new(limits.planning.max(1));
        Self {
            shared: Arc::new(Shared {
                downloads,
                gear,
                limits,
                planning,
                hold: Hold::new(limits),
                reserved: AtomicU64::new(0),
                finishing: Arc::default(),
            }),
            operations: Arc::new(Operations::default()),
            live: Arc::new(Live::default()),
        }
    }

    /// The scope of the session now: what [`Engine::run`] captures when it starts.
    #[must_use]
    pub fn scope(&self) -> RequestScope {
        self.shared.gear.scopes.current()
    }

    /// Whether a run is live now.
    #[must_use]
    pub fn is_live(&self) -> bool {
        self.live.flag.load(Ordering::SeqCst)
    }

    /// Stops every run under `scope` and returns at once, without waiting for a transfer to
    /// end. The sign-out and the server change call it after the generation is bumped.
    pub fn cancel(&self, scope: &RequestScope) {
        self.operations.cancel(scope);
    }

    /// [`Engine::cancel`] for the scope of the session now, then waits until no run is live: no
    /// transfer is left and the next run may start. Returns at once when none is live.
    pub async fn cancel_and_wait(&self) {
        self.cancel(&self.scope());
        until_free(&self.live).await;
    }

    /// Reconciles the records with the disk, then runs the queue: plans the chapters that are
    /// ready, transfers their files and reports. It returns when [`Engine::cancel`] stops it for
    /// its scope (see [`Engine`] for a session that ends without one).
    ///
    /// # Errors
    /// [`AlreadyRunning`] when another run is live; nothing is touched.
    pub async fn run(&self) -> Result<Cancelled, AlreadyRunning> {
        let (_exclusive, scope) = self.claim()?;
        Ok(self.work((scope, Arc::default())).await)
    }

    /// Takes the one run, under the scope of the session now.
    fn claim(&self) -> Result<(Exclusive, RequestScope), AlreadyRunning> {
        let downloads = &self.shared.downloads;
        let exclusive = Exclusive::take(&self.live, downloads).ok_or(AlreadyRunning)?;
        let scope = self.scope();
        downloads.counting.begin(&scope);
        downloads.unsaved.begin();
        Ok((exclusive, scope))
    }

    /// The run itself, for who holds the claim. It tells `signals` what it finds of the queue.
    async fn work(&self, (scope, signals): (RequestScope, Arc<Signals>)) -> Cancelled {
        let registration = self.operations.register(&scope);
        let mut run = Run::new(Arc::clone(&self.shared), scope);
        run.signals = signals;
        let ended = registration.run(drive(&mut run)).await;
        // Dropping a task set only asks its tasks to abort; they end, and let go of their temporary
        // files, later. Waiting here makes a returned run mean that no transfer is left.
        run.tasks.shutdown().await;
        drop(self.shared.finishing.write().await);
        self.shared.gear.sink.settled().await;
        run.sweep_all();
        ended.unwrap_or_else(|cancelled| cancelled)
    }

    /// Runs the queue until no chapter is queued or running, then stops it and returns after
    /// its transfers are gone: what the Worker and the foreground service call. A cancel or a
    /// change of session ends it earlier, as [`Drained::Cancelled`].
    ///
    /// It is idle too when all that is left is what this run cannot move, since the store did not
    /// take its state or cannot be read (#997): the next run reconciles it. The queue still has
    /// work then.
    ///
    /// The answer has the chapters that ended since the queue last ended, once it ended again
    /// ([`Ended`], #826): a run stopped with chapters left counts for the one that goes on with
    /// them, and the counts of a session that is over are told to nobody.
    ///
    /// # Errors
    /// [`AlreadyRunning`] when another run is live; nothing is touched.
    pub async fn drain(&self) -> Result<Drain, AlreadyRunning> {
        let (_exclusive, scope) = self.claim()?;
        let how = self.until_idle(&scope).await;
        let ended = self.shared.downloads.take_ended();
        Ok(told(Drain { how, ended }, (&scope, &self.scope())))
    }

    async fn until_idle(&self, scope: &RequestScope) -> Drained {
        let work = self.shared.downloads.watch_work();
        let signals = Arc::<Signals>::default();
        let mut run = std::pin::pin!(self.work((scope.clone(), Arc::clone(&signals))));
        let mut quiet = std::pin::pin!(idle(work, signals));
        tokio::select! {
            biased;
            _ = &mut run => return Drained::Cancelled,
            () = &mut quiet => {}
        }
        // The queue read is the one of the user of the session, so a sign-out makes it idle at
        // once, and that may win over the run noticing it. Cancelled is what it was (#781), and
        // the run is stopped under the scope it holds, not the one of whoever is there now.
        self.cancel(scope);
        run.await;
        Drained::Idle
    }
}

/// The answer of a drain that started in one session and ended in another or the same: a session
/// that changed meanwhile is a cancel, with nothing to tell.
fn told(drain: Drain, (started, now): (&RequestScope, &RequestScope)) -> Drain {
    if started.is_current(now) {
        drain
    } else {
        Drain::default()
    }
}

/// What [`Engine::drain`] answers: how it ended, and the chapters the run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Drain {
    /// How it ended.
    pub how: Drained,
    /// The chapters that ended; none while the queue still has a chapter queued, held or running.
    pub ended: Ended,
}

/// How [`Engine::drain`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Drained {
    /// No chapter is queued or running any more.
    Idle,
    /// A cancel or a change of session stopped the run first.
    #[default]
    Cancelled,
}

/// What a run tells who waits for its end.
#[derive(Debug, Default)]
struct Signals {
    /// A pass over the queue was made.
    begun: Notify,
    /// The run cannot move what is left (#997).
    stalled: Notify,
}

/// Returns when the queue has no work, the run cannot move what is left of it, or the object that
/// holds it is gone. A queue that is all held has none until the run went over it, which may let a
/// chapter go.
async fn idle(work: Watch<Work>, signals: Arc<Signals>) {
    signals.begun.notified().await;
    tokio::select! {
        () = no_work(work) => {}
        () = signals.stalled.notified() => {}
    }
}

async fn no_work(mut work: Watch<Work>) {
    while work.current() == Work::Pending && work.changed().await.is_some() {}
}

/// Waits until it is certain whether the server answers, when every chapter is held: in a new
/// process it seems to until a request fails, so each short run of a held queue would start
/// chapters only to hold them again (#852). A chapter that is ready waits for nothing.
async fn settle(shared: &Shared) {
    if shared.is_all_held() {
        shared.gear.reach.settled().await;
    }
}

async fn drive(run: &mut Run) -> Cancelled {
    run.reconcile();
    settle(&run.shared).await;
    while run.is_current() {
        run.tick();
        run.signals.begun.notify_one();
        run.wait().await;
    }
    Cancelled
}

/// What the loop of the engine holds and waits on: the changes of the records, whether the
/// server answers, the user of the session, and the tasks of the chapters running.
struct Run {
    shared: Arc<Shared>,
    scope: RequestScope,
    revision: watch::Receiver<u64>,
    reach: Box<dyn ReachWatch>,
    policy: Box<dyn PolicyWatch>,
    session: Box<dyn ScopeWatch>,
    tasks: JoinSet<ChapterId>,
    handles: HashMap<ChapterId, AbortHandle>,
    /// The chapters whose task was stopped and did not end yet.
    let_go: HashMap<task::Id, ChapterId>,
    /// Until when the server wants no request, when the last pass started nothing for it.
    held: Option<Instant>,
    /// Told after each pass over the queue.
    signals: Arc<Signals>,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Run").finish_non_exhaustive()
    }
}

/// Waits for a change of the session, or for the end of the hold the last pass met.
async fn session_or_end(session: &mut dyn ScopeWatch, held: Option<Instant>) {
    tokio::select! {
        () = session.changed() => {}
        () = reach(held) => {}
    }
}

/// Whether the record of a chapter still wants its task: it is running.
fn is_wanted(queue: &[Record], chapter: &ChapterId) -> bool {
    let own = |record: &&Record| record.chapter == *chapter;
    let found = queue.iter().find(own);
    found.is_some_and(|record| matches!(record.state, State::Running(_)))
}

const fn is_running(record: &Record) -> bool {
    matches!(record.state, State::Running(_))
}

/// Whether a record is work for a run: ready or running.
fn is_work(record: &Record) -> bool {
    is_running(record) || record.state == State::QUEUED
}

/// Stops the task of a chapter, and names it.
fn aborted((chapter, handle): (ChapterId, AbortHandle)) -> (task::Id, ChapterId) {
    handle.abort();
    (handle.id(), chapter)
}

/// The task that panicked, when the join says so; an abort is not a crash.
fn crashed_task(joined: Option<&Result<(task::Id, ChapterId), JoinError>>) -> Option<task::Id> {
    let error = joined?.as_ref().err()?;
    (!error.is_cancelled()).then(|| error.id())
}

/// The task a join is of.
fn task_of(joined: Option<&Result<(task::Id, ChapterId), JoinError>>) -> Option<task::Id> {
    let done = |ended: &(task::Id, ChapterId)| ended.0;
    joined.map(|ended| ended.as_ref().map_or_else(JoinError::id, done))
}

fn spawn_all(run: &mut Run, chapters: &[ChapterId]) {
    for chapter in chapters {
        run.spawn(chapter);
    }
}

impl Run {
    fn new(shared: Arc<Shared>, scope: RequestScope) -> Self {
        let reach = shared.gear.reach.watch();
        Self {
            revision: shared.downloads.subscribe(),
            reach,
            policy: shared.gear.policy.watch(),
            session: shared.gear.scopes.watch(),
            tasks: JoinSet::new(),
            handles: HashMap::new(),
            let_go: HashMap::new(),
            held: None,
            signals: Arc::default(),
            scope,
            shared,
        }
    }

    fn is_current(&self) -> bool {
        let current = self.shared.gear.scopes.current();
        self.scope.is_current(&current)
    }

    fn reconcile(&self) {
        let done = self.shared.downloads.reconcile();
        done.map_or_else(
            |error| tracing::warn!(%error, "downloads not reconciled at start"),
            drop,
        );
    }

    /// Waits for something to change: a record, the server, the end of a task, or that of the hold the
    /// last pass met.
    async fn wait(&mut self) {
        tokio::select! {
            _ = self.revision.changed() => {}
            _ = self.reach.changed() => {}
            _ = self.policy.changed() => {}
            () = session_or_end(&mut *self.session, self.held) => {}
            joined = self.tasks.join_next_with_id(), if !self.tasks.is_empty() => self.joined(joined),
        }
    }

    /// A task ended. One that panicked never reported, so its slot is released here and its
    /// chapter fails as unknown instead of staying `Running` with nothing running. An aborted
    /// task was let go by [`is_wanted`] and has nothing to report.
    fn joined(&mut self, joined: Option<Result<(task::Id, ChapterId), JoinError>>) {
        let crashed = crashed_task(joined.as_ref());
        let let_go = task_of(joined.as_ref()).and_then(|task| self.let_go.remove(&task));
        let sweep = |chapter: ChapterId| self.shared.downloads.sweep_deleted(&chapter);
        let_go.map(sweep).unwrap_or_default();
        joined
            .and_then(Result::ok)
            .iter()
            .for_each(|(_, chapter)| self.handles.remove(chapter).map_or((), drop));
        crashed.map(|task| self.crashed(task)).unwrap_or_default();
    }

    fn crashed(&mut self, task: task::Id) {
        let found = self.handles.iter().find(|(_, handle)| handle.id() == task);
        let chapter = found.map(|(chapter, _)| chapter.clone());
        chapter
            .map(|chapter| self.fail(&chapter))
            .unwrap_or_default();
    }

    fn fail(&mut self, chapter: &ChapterId) {
        tracing::error!(chapter = %chapter.as_str(), "a download task panicked");
        self.handles.remove(chapter);
        self.report_crash(chapter);
    }

    fn report_crash(&self, chapter: &ChapterId) {
        let current = self.shared.gear.scopes.current();
        let event = Event::Stopped(Failure::Unknown);
        let live = self.scope.is_current(&current);
        let reported = live.then(|| self.shared.downloads.report(chapter, event));
        let refused = matches!(reported, Some(Err(DownloadError::Store(_))));
        refused.then(|| self.leave_unsaved(chapter));
    }

    /// Leaves a chapter of this run for a later one: the store did not take its state (#997).
    fn leave_unsaved(&self, chapter: &ChapterId) {
        let downloads = &self.shared.downloads;
        let paused = (downloads.ports.records.owner(), chapter.clone());
        downloads.unsaved.note(paused, &self.shared.limits);
    }

    /// One pass over the queue: let go of the chapters nobody wants, hold or release the ones
    /// that need the server, and start the ones that are ready.
    ///
    /// A queue that cannot be read says nothing of who is still wanted: the tasks go on.
    fn tick(&mut self) {
        let now = Instant::now();
        let read = self.shared.downloads.queue();
        read.map(|queue| self.pass(&queue, now)).unwrap_or_default();
        self.stall(now);
    }

    fn pass(&mut self, queue: &[Record], now: Instant) {
        self.let_go(queue);
        let server = self.shared.gate(queue, now);
        self.start(queue, (server, now));
    }

    /// Whether the queue has work and all of it is beyond this run. With no task, a running record
    /// is one whose end could not be saved, and that the reconcile could not queue again.
    fn is_left(&self, queue: &[Record], now: Instant) -> bool {
        let mut work = queue.iter().filter(|record| is_work(record)).peekable();
        work.peek().is_some()
            && work.all(|record| is_running(record) || self.shared.is_unsaved(record, now))
    }

    /// Tells that the run cannot move what is left, once no task of it is on: all the work of the
    /// queue is beyond it, or the queue cannot be read (#997). It reads the queue again, since the
    /// pass may have let a held chapter go.
    fn stall(&self, now: Instant) {
        let idle = self.handles.is_empty();
        let stalled = idle && self.cannot_move(now);
        stalled.then(|| self.signals.stalled.notify_one());
    }

    fn cannot_move(&self, now: Instant) -> bool {
        let read = self.shared.downloads.queue();
        read.map_or(true, |queue| self.is_left(&queue, now))
    }

    /// Stops the tasks nobody wants. Each leaves the bytes it saved, for the transfer that goes on
    /// with them, and [`Run::joined`] deletes them when the chapter was deleted.
    fn let_go(&mut self, queue: &[Record]) {
        let unwanted = |chapter: &ChapterId, _: &mut AbortHandle| !is_wanted(queue, chapter);
        let stopped = self.handles.extract_if(unwanted);
        self.let_go.extend(stopped.map(aborted));
    }

    /// Deletes what the tasks that were stopped left of chapters that are deleted, once all of them
    /// ended.
    fn sweep_all(&self) {
        let stopped = self.let_go.values().chain(self.handles.keys());
        stopped.for_each(|chapter| self.shared.downloads.sweep_deleted(chapter));
    }

    /// Takes the ready chapters, in queue order, up to the free slots; none while the server is
    /// out of reach or wants no request: they stay queued.
    fn start(&mut self, queue: &[Record], (server, now): (Link, Instant)) {
        let free = self
            .shared
            .limits
            .running
            .saturating_sub(self.handles.len());
        self.held = self.shared.hold.leave().err().map(Closed::until);
        let room = match (server, self.held) {
            (Link::Reachable, None) => free,
            _ => 0,
        };
        let ready = queue
            .iter()
            .filter(|record| record.state == State::QUEUED)
            .filter(|record| !self.handles.contains_key(&record.chapter))
            .filter(|record| !self.shared.is_unsaved(record, now))
            .take(room)
            .map(|record| record.chapter.clone());
        let taken: Vec<_> = ready.filter(|chapter| self.started(chapter)).collect();
        spawn_all(self, &taken);
    }

    /// Whether a chapter is now running. One the store does not take is left for a later run.
    fn started(&self, chapter: &ChapterId) -> bool {
        let reported = self.shared.downloads.report(chapter, Event::Started);
        let refused = matches!(reported, Err(DownloadError::Store(_)));
        refused.then(|| self.leave_unsaved(chapter));
        reported.is_ok()
    }

    fn spawn(&mut self, chapter: &ChapterId) {
        let shared = Arc::clone(&self.shared);
        let task = Task::new(shared, self.scope.clone(), chapter.clone());
        let handle = self.tasks.spawn(task.execute());
        self.handles.insert(chapter.clone(), handle);
    }
}
