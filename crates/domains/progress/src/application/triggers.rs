//! Starts the runs by itself (#568). The rule is [`Schedule`]; this is the task that feeds it:
//! the saves and the asks of this object, the scope of the session, the reachability and the
//! lifecycle. One run is active per (generation, user), which is what a [`Scope`] is.

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::{AbortHandle, JoinSet};
use tokio::time::Instant;

use crate::application::progress::Progress;
use crate::domain::{
    Ask, Conditions, Ended, Link, Schedule, Scope, Server, Shown, Start, SyncError, SyncServer,
    SyncSignals, Waiting, WriteError,
};

/// What was asked of the triggers, counted, so that nothing is lost when two come at once.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Asks {
    saved: u64,
    send: u64,
    opened: u64,
}

impl Asks {
    pub(super) const fn save(&mut self) {
        self.saved = self.saved.wrapping_add(1);
    }

    pub(super) const fn send(&mut self) {
        self.send = self.send.wrapping_add(1);
    }

    pub(super) const fn open(&mut self) {
        self.opened = self.opened.wrapping_add(1);
    }
}

/// The running triggers. Dropping it stops them and the run they started.
#[derive(Debug)]
pub struct Syncing(AbortHandle);

impl Drop for Syncing {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Progress {
    /// Starts runs against `server` by itself, on `runtime`, until the returned handle is
    /// dropped. There is one of these per object.
    #[must_use]
    pub fn start_sync(
        &self,
        runtime: &Handle,
        (server, signals): (Arc<dyn SyncServer>, Box<dyn SyncSignals>),
    ) -> Syncing {
        // Subscribed here, so that what is asked right after this call is seen.
        let asks = self.asks.subscribe();
        let triggers = Triggers::new(self.clone(), server);
        Syncing(
            runtime
                .spawn(follow(triggers, asks, signals))
                .abort_handle(),
        )
    }

    /// Sends what waits now, if anything does: the reader was left, or changed chapter.
    pub fn send_now(&self) {
        self.asks.send_modify(Asks::send);
    }

    /// A chapter was opened: a run starts beside it, which brings the server's position of it
    /// (`READ-C31`). Nothing is asked for a guest or while the server does not answer.
    pub fn opened(&self) {
        self.asks.send_modify(Asks::open);
    }

    fn waiting(&self, scope: &Scope) -> Waiting {
        let user = scope.user();
        let rows = self.store.unsynced_progress(user).unwrap_or_default();
        let row = rows.iter().any(|row| !self.volatile.is_refused(user, row));
        let marks = self.store.marks_to_send(user).unwrap_or_default();
        let waits = row || !marks.is_empty();
        let something = waits.then_some(Waiting::Something);
        something.unwrap_or(Waiting::Nothing)
    }
}

/// One run of `scope`, and how it ended.
async fn run(progress: Progress, scope: Scope, server: Arc<dyn SyncServer>) -> (Scope, Ended) {
    let operation = progress.begin();
    // The session changed since the run was decided on: the new one gets its own.
    if *operation.scope() != scope {
        return (scope, Ended::Dropped);
    }
    let done = operation.sync(&*server).await;
    (scope, ended(done))
}

const fn ended(done: Result<(), SyncError>) -> Ended {
    match done {
        Ok(()) => Ended::Done,
        Err(SyncError::Write(WriteError::Cancelled | WriteError::Stale)) => Ended::Dropped,
        Err(SyncError::Throttled(wait)) => Ended::Failed(wait),
        Err(_) => Ended::Failed(None),
    }
}

/// Sleeps until `due`; for ever with none, so that no timer runs without need.
async fn sleep(due: Option<Instant>) {
    match due {
        Some(due) => tokio::time::sleep_until(due).await,
        None => pending().await,
    }
}

struct Triggers {
    progress: Progress,
    server: Arc<dyn SyncServer>,
    began: Instant,
    scope: Scope,
    schedule: Schedule,
    seen: Asks,
    shown: Option<Shown>,
    runs: JoinSet<(Scope, Ended)>,
}

/// What woke the task.
enum Wake {
    Asked,
    Signal,
    Due,
    Ran(Option<(Scope, Ended)>),
    Gone,
}

impl Triggers {
    fn new(progress: Progress, server: Arc<dyn SyncServer>) -> Self {
        let scope = progress.scope();
        Self {
            progress,
            server,
            began: Instant::now(),
            scope,
            schedule: Schedule::default(),
            seen: Asks::default(),
            shown: None,
            runs: JoinSet::new(),
        }
    }
}

async fn follow(
    mut triggers: Triggers,
    mut asks: watch::Receiver<Asks>,
    mut signals: Box<dyn SyncSignals>,
) {
    let mut wake = Wake::Signal;
    while !matches!(wake, Wake::Gone) {
        let asked = *asks.borrow_and_update();
        take(&mut triggers, wake, (&asked, signals.conditions()));
        wake = wait(&mut triggers, &mut asks, &mut *signals).await;
    }
}

async fn wait(
    triggers: &mut Triggers,
    asks: &mut watch::Receiver<Asks>,
    signals: &mut dyn SyncSignals,
) -> Wake {
    // A guest has no schedule that is open, so no timer.
    let due = triggers.schedule.due();
    let due = due.and_then(|due| triggers.began.checked_add(due));
    tokio::select! {
        changed = asks.changed() => changed.map_or(Wake::Gone, |()| Wake::Asked),
        changed = signals.changed() => changed.map_or(Wake::Gone, |()| Wake::Signal),
        () = sleep(due) => Wake::Due,
        Some(ran) = triggers.runs.join_next() => Wake::Ran(ran.ok()),
    }
}

/// A new session starts over: no delay, no pause and no run of the one before count.
fn rescope(triggers: &mut Triggers) {
    let scope = triggers.progress.scope();
    let same = scope == triggers.scope;
    triggers.scope = scope;
    if !same {
        triggers.schedule = Schedule::default();
    }
}

/// Feeds the schedule with what is new, and starts what it says.
fn take(triggers: &mut Triggers, wake: Wake, (asks, conditions): (&Asks, Conditions)) {
    rescope(triggers);
    let now = triggers.began.elapsed();
    let signed_in = !triggers.scope.user().is_guest();
    let ready = signed_in && conditions.server == Server::Reachable;
    let link = if ready { Link::Ready } else { Link::Away };
    // Saves first: a run that the new state starts takes them.
    let before = std::mem::replace(&mut triggers.seen, *asks);
    let saved = signed_in && before.saved != asks.saved;
    saved.then(|| triggers.schedule.saved(now));
    let reached = triggers.schedule.reached(now, link);
    start_if(triggers, reached);
    let shown = triggers.shown.replace(conditions.app);
    let hidden = shown == Some(Shown::Foreground) && conditions.app == Shown::Background;
    let send = (hidden || before.send != asks.send).then_some(Ask::Send);
    let opened = (before.opened != asks.opened).then_some(Ask::Opened);
    if let Some(ask) = opened.or(send) {
        ask_for(triggers, now, ask);
    }
    woken(triggers, now, wake);
}

fn woken(triggers: &mut Triggers, now: Duration, wake: Wake) {
    match wake {
        Wake::Due => fire(triggers, now),
        Wake::Ran(Some((scope, ended))) if scope == triggers.scope => finish(triggers, now, ended),
        _ => (),
    }
}

fn ask_for(triggers: &mut Triggers, now: Duration, ask: Ask) {
    let waiting = || triggers.progress.waiting(&triggers.scope);
    let start = triggers.schedule.ask((now, ask), waiting);
    start_if(triggers, start);
}

fn fire(triggers: &mut Triggers, now: Duration) {
    let waiting = || triggers.progress.waiting(&triggers.scope);
    let start = triggers.schedule.fire(now, waiting);
    start_if(triggers, start);
}

fn finish(triggers: &mut Triggers, now: Duration, ended: Ended) {
    let waiting = || triggers.progress.waiting(&triggers.scope);
    let start = triggers.schedule.ended((now, ended), waiting);
    start_if(triggers, start);
}

fn start_if(triggers: &mut Triggers, start: Start) {
    if start == Start::Run {
        let scope = triggers.scope.clone();
        let server = Arc::clone(&triggers.server);
        triggers
            .runs
            .spawn(run(triggers.progress.clone(), scope, server));
    }
}
