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
use tokio::sync::{Notify, Semaphore, watch};
use tokio::task::{self, AbortHandle, JoinError, JoinSet};

use crate::application::downloads::Downloads;
use crate::application::ended::Ended;
use crate::application::operations::{Cancelled, Operations};
use crate::application::task::Task;
use crate::application::watch::Watch;
use crate::domain::{
    Event, Failure, Files, Kinds, Limits, Link, Manifests, Network, Policy, PolicyWatch, Queued,
    Reach, ReachWatch, Record, ScopeWatch, Scopes, Sink, State, Terms, Verdict, Waiting, Work,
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
    /// The bytes the files in transfer declared, so that the free-space floor holds across the
    /// chapters running and not for each file alone.
    pub(super) reserved: AtomicU64,
}

impl Shared {
    pub(super) fn files(&self) -> &dyn Files {
        &*self.downloads.ports.files
    }
}

/// The file transfer of the downloads.
///
/// [`Engine::run`] runs the queue until [`Engine::cancel`] stops it for a scope. `cancel` is the
/// contract: the sign-out and the server change call it, and the transfers in flight are dropped
/// with their temporary files. A write that comes after the session ended is refused whether or
/// not `cancel` was called, and a run notices a session that is over at its next wake-up, but
/// nothing wakes it for that, so a caller must not rely on it. The records stay as they were; the
/// next [`Engine::run`] reconciles them (a running chapter is planned again) before it starts.
///
/// One run at a time: a second [`Engine::run`] while one is live is [`AlreadyRunning`], because
/// its reconcile would delete the temporary files and reset the running records of the first.
/// After a [`Engine::cancel`], wait for the first run to return before starting the next.
#[derive(Debug)]
pub struct Engine {
    shared: Arc<Shared>,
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
                reserved: AtomicU64::new(0),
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
        Ok(self.work(scope).await)
    }

    /// Takes the one run, under the scope of the session now.
    fn claim(&self) -> Result<(Exclusive, RequestScope), AlreadyRunning> {
        let downloads = &self.shared.downloads;
        let exclusive = Exclusive::take(&self.live, downloads).ok_or(AlreadyRunning)?;
        let scope = self.scope();
        downloads.counting.begin(&scope);
        Ok((exclusive, scope))
    }

    /// The run itself, for who holds the claim.
    async fn work(&self, scope: RequestScope) -> Cancelled {
        let registration = self.operations.register(&scope);
        let mut run = Run::new(Arc::clone(&self.shared), scope);
        let ended = registration.run(drive(&mut run)).await;
        // Dropping a task set only asks its tasks to abort; they end, and their temporary files
        // go, later. Waiting here makes a returned run mean that no transfer is left.
        run.tasks.shutdown().await;
        ended.unwrap_or_else(|cancelled| cancelled)
    }

    /// Runs the queue until no chapter is queued or running, then stops it and returns after
    /// its transfers are gone: what the Worker and the foreground service call. A cancel or a
    /// change of session ends it earlier, as [`Drained::Cancelled`].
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
        let mut run = std::pin::pin!(self.work(scope.clone()));
        let mut quiet = std::pin::pin!(idle(work));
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

/// Returns when the queue has no work, or the object that holds it is gone.
async fn idle(mut work: Watch<Work>) {
    while work.current() == Work::Pending && work.changed().await.is_some() {}
}

async fn drive(run: &mut Run) -> Cancelled {
    run.reconcile();
    while run.is_current() {
        run.tick();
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
    server: Link,
    tasks: JoinSet<ChapterId>,
    handles: HashMap<ChapterId, AbortHandle>,
}

impl std::fmt::Debug for Run {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Run").finish_non_exhaustive()
    }
}

const BLOCK: Event = Event::Blocked(Waiting::Connection);
const HOLD: Event = Event::Blocked(Waiting::UnmeteredNetwork);

/// What the connection does to a chapter (`DOWN-O3`): with the server out of reach a chapter
/// that is ready waits for it instead of starting to plan, and when it answers again the waiting
/// ones go on. A chapter already running is left to its own tries: a request that finds the
/// server gone ends it as waiting, and one that only timed out is tried again up to its limit,
/// so that a flapping probe cannot restart its count for ever.
///
/// The rule of the book type (`DOWN-C13`) holds a chapter that is ready, or waits for the
/// connection, while the network is not the unmetered one it asks for, and releases it when the
/// rule or the network changes. The connection comes first: with the server out of reach the
/// cause is the connection, whatever the rule says.
const fn gated(state: State, server: Link, verdict: Verdict) -> Option<Event> {
    match (state, server, verdict) {
        (State::Queued(Queued::Ready), Link::Unreachable, _) => Some(BLOCK),
        (
            State::Queued(Queued::Ready | Queued::Waiting(Waiting::Connection)),
            Link::Reachable,
            Verdict::Hold,
        ) => Some(HOLD),
        (State::Queued(Queued::Waiting(Waiting::Connection)), Link::Reachable, Verdict::Allow)
        | (State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)), _, Verdict::Allow) => {
            Some(Event::Unblocked)
        }
        _ => None,
    }
}

/// Whether the record of a chapter still wants its task: it is running. A task nobody wants
/// is aborted, and its temporary file goes with it.
fn is_wanted(queue: &[Record], chapter: &ChapterId, handle: &AbortHandle) -> bool {
    let running = |record: &&Record| record.chapter == *chapter;
    let found = queue.iter().find(running);
    let wanted = found.is_some_and(|record| matches!(record.state, State::Running(_)));
    if !wanted {
        handle.abort();
    }
    wanted
}

/// The task that panicked, when the join says so; an abort is not a crash.
fn crashed_task(joined: Option<&Result<(task::Id, ChapterId), JoinError>>) -> Option<task::Id> {
    let error = joined?.as_ref().err()?;
    (!error.is_cancelled()).then(|| error.id())
}

fn spawn_all(run: &mut Run, chapters: &[ChapterId]) {
    for chapter in chapters {
        run.spawn(chapter);
    }
}

fn started(downloads: &Downloads, chapter: &ChapterId) -> bool {
    downloads.report(chapter, Event::Started).is_ok()
}

impl Run {
    fn new(shared: Arc<Shared>, scope: RequestScope) -> Self {
        let reach = shared.gear.reach.watch();
        Self {
            revision: shared.downloads.subscribe(),
            server: reach.current(),
            reach,
            policy: shared.gear.policy.watch(),
            session: shared.gear.scopes.watch(),
            tasks: JoinSet::new(),
            handles: HashMap::new(),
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

    /// Waits for something to change: a record, the server, or the end of a task.
    async fn wait(&mut self) {
        tokio::select! {
            _ = self.revision.changed() => {}
            seen = self.reach.changed() => self.server = seen.unwrap_or(self.server),
            _ = self.policy.changed() => {}
            () = self.session.changed() => {}
            joined = self.tasks.join_next_with_id(), if !self.tasks.is_empty() => self.joined(joined),
        }
    }

    /// A task ended. One that panicked never reported, so its slot is released here and its
    /// chapter fails as unknown instead of staying `Running` with nothing running. An aborted
    /// task was let go by [`is_wanted`] and has nothing to report.
    fn joined(&mut self, joined: Option<Result<(task::Id, ChapterId), JoinError>>) {
        let crashed = crashed_task(joined.as_ref());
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
        let current = self.shared.gear.scopes.current();
        let event = Event::Stopped(Failure::Unknown);
        let live = self.scope.is_current(&current);
        let reported = live.then(|| self.shared.downloads.report(chapter, event));
        reported.into_iter().for_each(drop);
    }

    /// One pass over the queue: let go of the chapters nobody wants, hold or release the ones
    /// that need the server, and start the ones that are ready.
    fn tick(&mut self) {
        let queue = self.shared.downloads.queue().unwrap_or_default();
        self.handles
            .retain(|chapter, handle| is_wanted(&queue, chapter, handle));
        self.gate(&queue);
        self.start(&queue);
    }

    fn gate(&self, queue: &[Record]) {
        let downloads = &self.shared.downloads;
        let terms = self.shared.gear.policy.current();
        let held = queue
            .iter()
            .filter_map(|record| Some((&record.chapter, self.event_for(terms, record)?)));
        held.for_each(|(chapter, event)| downloads.report(chapter, event).map_or((), drop));
    }

    fn event_for(&self, terms: Terms, record: &Record) -> Option<Event> {
        gated(record.state, self.server, self.verdict(terms, record))
    }

    /// What the rule of the book type says about a queued chapter; only a queued chapter is
    /// asked, so a long queue of finished ones costs no lookup.
    fn verdict(&self, terms: Terms, record: &Record) -> Verdict {
        match record.state {
            State::Queued(_) => terms.verdict(self.shared.gear.kinds.book_type_of(&record.chapter)),
            _ => Verdict::Allow,
        }
    }

    /// Takes the ready chapters, in queue order, up to the free slots; none while the server is
    /// out of reach.
    fn start(&mut self, queue: &[Record]) {
        let free = self
            .shared
            .limits
            .running
            .saturating_sub(self.handles.len());
        let room = match self.server {
            Link::Reachable => free,
            Link::Unreachable => 0,
        };
        let ready = queue
            .iter()
            .filter(|record| record.state == State::QUEUED)
            .filter(|record| !self.handles.contains_key(&record.chapter))
            .take(room)
            .map(|record| record.chapter.clone());
        let downloads = &self.shared.downloads;
        let taken: Vec<_> = ready
            .filter(|chapter| started(downloads, chapter))
            .collect();
        spawn_all(self, &taken);
    }

    fn spawn(&mut self, chapter: &ChapterId) {
        let shared = Arc::clone(&self.shared);
        let task = Task::new(shared, self.scope.clone(), chapter.clone());
        let handle = self.tasks.spawn(task.execute());
        self.handles.insert(chapter.clone(), handle);
    }
}
