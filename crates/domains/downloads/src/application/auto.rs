//! The automatic download of new chapters (#570): the per-book value, and the check that queues
//! what the server lists beyond what the ledger has seen.
//!
//! The check is orchestration, so it is Rust's (`#331` decision 3): [`AutoDownload::follow`]
//! runs it at start, when the app comes to the foreground and when the server is reachable again,
//! skipped when one ran in the last hour (`DOWN-C16`); the shell's periodic Worker asks for one
//! through [`AutoDownload::check_within`] (`DOWN-C17`). One check of every book runs at a time,
//! and it gives way between two requests to the check of a book that is turned on.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use gatuno_core::{BookId, ChapterId, ErrorCode, RequestScope};
use tokio::sync::{Mutex, watch};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::application::downloads::Downloads;
use crate::application::watch::{Reader, Watch};
use crate::domain::{
    BATCH, Baseline, DownloadError, Known, Ledger, Link, Listed, Listing, ListingError, Listings,
    Reach, Recorded, Scopes, Setting, SignalWatch, Signals, Standing, Standings, Tracked, Wanted,
    decide,
};

/// A check is skipped when one ran this recently (`DOWN-C16`).
pub const STALE_AFTER: Duration = Duration::from_hours(1);

/// What a check of the periodic Worker may take (`DOWN-C17`).
pub const WORKER_BUDGET: Duration = Duration::from_mins(8);

/// What a check started by a signal may take: nobody asked for it, and the books it does not reach
/// go first next time.
const FOREGROUND_BUDGET: Duration = Duration::from_mins(2);

/// What the check works through.
#[derive(Debug, Clone)]
pub struct AutoPorts {
    /// The per-book values and the chapters seen.
    pub ledger: Arc<dyn Ledger>,
    /// The chapters of many books.
    pub listing: Arc<dyn Listing>,
    /// Whether a user is signed in and a server is set.
    pub standings: Arc<dyn Standings>,
    /// What makes a check due.
    pub signals: Arc<dyn Signals>,
    /// The scope of the session.
    pub scopes: Arc<dyn Scopes>,
    /// Whether the server answers.
    pub reach: Arc<dyn Reach>,
}

/// How a check ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every book asked for was read; the number of chapters queued.
    Done(u32),
    /// One ran recently, so none did.
    Skipped,
    /// Nobody is signed in (`DOWN-C17`).
    SignedOut,
    /// No server is set (`DOWN-C17`).
    NoServer,
    /// The server cannot be reached: nothing was read, and it does not count as tried
    /// (`DOWN-O5`).
    Offline,
    /// The session changed while it ran: it stopped writing.
    SessionChanged,
    /// A stop, or the end of the budget, came first; the books not read go first next time.
    Stopped,
    /// The server answered with a failure, or the store could not be read or written.
    Failed(ErrorCode),
}

/// What a check captured when it started: the session it runs for, the stops it has seen and
/// when its budget ends.
struct Pass {
    scope: RequestScope,
    stops: u64,
    deadline: Option<Instant>,
}

/// What one check is asked to do.
struct Plan {
    only: Option<BookId>,
    stale_after: Option<Duration>,
    budget: Option<Duration>,
}

/// When a full check started, and for which session: another user is not skipped by it.
#[derive(Debug)]
struct Stamp {
    scope: RequestScope,
    started: Instant,
}

/// The next step of a check after a batch of books.
enum Step {
    Next(u32),
    End(Outcome),
}

/// The automatic download of new chapters.
#[derive(Debug)]
pub struct AutoDownload {
    downloads: Arc<Downloads>,
    ports: AutoPorts,
    /// When the last full check started; held for the whole of a full check, which makes them
    /// one at a time.
    last: Mutex<Option<Stamp>>,
    /// Held for one request and the writes that follow it. The lock is fair, so a book that is
    /// turned on waits for the request that runs and not for the rest of a full check (#772).
    turn: Mutex<()>,
    stops: AtomicU64,
    revision: watch::Sender<u64>,
}

impl AutoDownload {
    /// The automatic download over the downloads object and its ports.
    #[must_use]
    pub fn new(downloads: Arc<Downloads>, ports: AutoPorts) -> Self {
        let (revision, _) = watch::channel(0);
        Self {
            downloads,
            ports,
            last: Mutex::new(None),
            turn: Mutex::new(()),
            stops: AtomicU64::new(0),
            revision,
        }
    }

    /// The value of a book (`DOWN-C14`).
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn setting(&self, book: &BookId) -> Result<Setting, DownloadError> {
        Ok(setting_of(self.ports.ledger.find(book)?.as_ref()))
    }

    /// Sets the value of a book. Turning it on downloads nothing: the chapters that exist then
    /// are recorded as already seen, by a check of that book that runs at once. A server that
    /// cannot be reached leaves it to the next check, which records them instead of queueing
    /// (`DOWN-C14`).
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub async fn set(&self, book: &BookId, setting: Setting) -> Result<(), DownloadError> {
        turned(self, book, setting).await
    }

    /// Whether some book has automatic download on, as a watchable value: what the periodic
    /// check of the shell is scheduled for (`DOWN-C17`).
    #[must_use]
    pub fn watch_wanted(&self) -> Watch<Wanted> {
        let ledger = Arc::clone(&self.ports.ledger);
        let read: Reader<Wanted> = Arc::new(move || wanted_of(&*ledger));
        Watch::new(self.revision.subscribe(), read)
    }

    /// The value of a book as a watchable value, for the screen that shows it (#464).
    #[must_use]
    pub fn watch_setting(&self, book: &BookId) -> Watch<Setting> {
        let (ledger, book) = (Arc::clone(&self.ports.ledger), book.clone());
        let read: Reader<Setting> =
            Arc::new(move || Some(setting_of(ledger.find(&book).ok()?.as_ref())));
        Watch::new(self.revision.subscribe(), read)
    }

    fn touched(&self) {
        self.revision
            .send_modify(|count| *count = count.saturating_add(1));
    }

    /// Stops the checks that run now, before the next book or batch.
    pub fn stop(&self) {
        self.stops.fetch_add(1, Ordering::SeqCst);
    }

    /// A check of every book, unless one ran in the last `age` (`DOWN-C16`).
    pub async fn check_if_stale(&self, age: Duration) -> Outcome {
        let plan = Plan {
            only: None,
            stale_after: Some(age),
            budget: Some(FOREGROUND_BUDGET),
        };
        run(self, plan).await
    }

    /// A check of every book that stops reading before `budget` has passed: what the periodic
    /// Worker asks for (`DOWN-C17`).
    pub async fn check_within(&self, budget: Duration) -> Outcome {
        let plan = Plan {
            only: None,
            stale_after: None,
            budget: Some(budget),
        };
        run(self, plan).await
    }

    /// A check of one book; it counts for no full check, and waits for none to end.
    pub async fn check_book(&self, book: &BookId) -> Outcome {
        let plan = Plan {
            only: Some(book.clone()),
            stale_after: None,
            budget: None,
        };
        run(self, plan).await
    }

    /// Follows the signals on the runtime the caller is in: a check now, and one at each signal
    /// that makes it due. It ends when the returned handle is dropped.
    #[must_use]
    pub fn follow(self: &Arc<Self>) -> Following {
        let signals = self.ports.signals.watch();
        let task = tokio::spawn(follow(Arc::clone(self), signals));
        Following(task.abort_handle())
    }

    /// Why no check can start, when so.
    fn refused(&self) -> Option<Outcome> {
        match self.ports.standings.standing() {
            Standing::SignedOut => Some(Outcome::SignedOut),
            Standing::NoServer => Some(Outcome::NoServer),
            Standing::Ready => (self.ports.reach.watch().current() == Link::Unreachable)
                .then_some(Outcome::Offline),
        }
    }

    /// Why the check must not go on to the next book.
    fn interrupted(&self, pass: &Pass) -> Option<Outcome> {
        let changed = !pass.scope.is_current(&self.ports.scopes.current());
        let stopped = self.stops.load(Ordering::SeqCst) != pass.stops;
        let late = pass
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline);
        changed
            .then_some(Outcome::SessionChanged)
            .or_else(|| (stopped || late).then_some(Outcome::Stopped))
    }
}

async fn turned(auto: &AutoDownload, book: &BookId, setting: Setting) -> Result<(), DownloadError> {
    match setting {
        Setting::Enabled => auto.ports.ledger.turn_on(book)?,
        Setting::Disabled => auto.ports.ledger.turn_off(book)?,
    }
    auto.touched();
    if setting == Setting::Enabled {
        auto.check_book(book).await;
    }
    Ok(())
}

async fn run(auto: &AutoDownload, plan: Plan) -> Outcome {
    match plan.only {
        Some(_) => one(auto, &plan).await,
        None => full(auto, &plan).await,
    }
}

async fn one(auto: &AutoDownload, plan: &Plan) -> Outcome {
    match auto.refused() {
        Some(outcome) => outcome,
        None => pass(auto, plan).await,
    }
}

async fn full(auto: &AutoDownload, plan: &Plan) -> Outcome {
    let mut last = auto.last.lock().await;
    match skipped(auto, plan, last.as_ref()) {
        Some(outcome) => outcome,
        None => counted(auto, plan, &mut last).await,
    }
}

fn skipped(auto: &AutoDownload, plan: &Plan, last: Option<&Stamp>) -> Option<Outcome> {
    fresh(last, plan.stale_after, &auto.ports.scopes.current())
        .then_some(Outcome::Skipped)
        .or_else(|| auto.refused())
}

/// Runs a full check; it counts as tried from its start, unless the server did not answer.
async fn counted(auto: &AutoDownload, plan: &Plan, last: &mut Option<Stamp>) -> Outcome {
    *last = Some(Stamp {
        scope: auto.ports.scopes.current(),
        started: Instant::now(),
    });
    let outcome = pass(auto, plan).await;
    if outcome == Outcome::Offline {
        *last = None;
    }
    outcome
}

async fn pass(auto: &AutoDownload, plan: &Plan) -> Outcome {
    let started = Pass {
        scope: auto.ports.scopes.current(),
        stops: auto.stops.load(Ordering::SeqCst),
        deadline: plan
            .budget
            .and_then(|budget| Instant::now().checked_add(budget)),
    };
    match auto.ports.ledger.tracked() {
        Ok(all) => batches(auto, &started, only(all, plan.only.as_ref())).await,
        Err(_) => Outcome::Failed(ErrorCode::Transient),
    }
}

async fn batches(auto: &AutoDownload, pass: &Pass, tracked: Vec<Tracked>) -> Outcome {
    let mut queued = 0_u32;
    for batch in tracked.chunks(BATCH) {
        match listed_batch(auto, pass, batch).await {
            Step::Next(count) => queued = queued.saturating_add(count),
            Step::End(outcome) => return outcome,
        }
    }
    Outcome::Done(queued)
}

async fn listed_batch(auto: &AutoDownload, pass: &Pass, batch: &[Tracked]) -> Step {
    let _turn = auto.turn.lock().await;
    match auto.interrupted(pass) {
        Some(outcome) => Step::End(outcome),
        None => listing(auto, pass, batch).await,
    }
}

async fn listing(auto: &AutoDownload, pass: &Pass, batch: &[Tracked]) -> Step {
    let books: Vec<BookId> = batch.iter().map(|each| each.book.clone()).collect();
    match auto.ports.listing.list(&books).await {
        Ok(listed) => each(auto, pass, (batch, &listed)),
        Err(failure) => Step::End(unlisted(failure)),
    }
}

/// Reads each book of a batch, the one after the other.
fn each(auto: &AutoDownload, pass: &Pass, (batch, listed): (&[Tracked], &Listings)) -> Step {
    let mut queued = 0_u32;
    for tracked in batch {
        match auto.interrupted(pass) {
            Some(outcome) => return Step::End(outcome),
            None => queued = queued.saturating_add(book(auto, pass, (tracked, listed))),
        }
    }
    Step::Next(queued)
}

/// Checks one book: the chapters it queued. A failure is logged and the book is tried again by
/// the next check.
fn book(auto: &AutoDownload, pass: &Pass, (tracked, listed): (&Tracked, &Listings)) -> u32 {
    let chapters = listed.get(&tracked.book);
    let done = chapters.map_or_else(
        || missing(auto, tracked),
        |found| settle(auto, pass, (tracked, found)),
    );
    done.unwrap_or_else(logged)
}

fn logged(failure: DownloadError) -> u32 {
    tracing::warn!(%failure, "the check of a book failed");
    0
}

/// A book the server did not return (deleted, hidden from this user, or its chapters could not be
/// read): the value stays and the other books go first next time.
fn missing(auto: &AutoDownload, tracked: &Tracked) -> Result<u32, DownloadError> {
    auto.ports.ledger.touch(tracked)?;
    Ok(0)
}

/// Queues the new chapters of a book and then records them, so that a failure in between leaves
/// them new and the next check tries again instead of losing them.
fn settle(
    auto: &AutoDownload,
    pass: &Pass,
    (tracked, listed): (&Tracked, &[Listed]),
) -> Result<u32, DownloadError> {
    let tracked = &refreshed(auto, tracked)?;
    let decision = decide(tracked, listed, &known(auto, tracked)?);
    if !still_wanted(auto, pass, tracked)? {
        return Ok(0);
    }
    let queued = auto.downloads.queue_for(&tracked.book, &decision.queue)?;
    match auto.ports.ledger.record(tracked, &decision.record)? {
        Recorded::Written => Ok(queued.changed),
        // Turned off or on again while queueing: take the chapters back.
        Recorded::Stale => take_back(auto, &decision.queue),
    }
}

/// The book as the ledger has it now. A full check reads the ledger once, and a check of this book
/// may have taken its baseline since: the old value would replace that baseline and lose what was
/// published after it.
fn refreshed(auto: &AutoDownload, read: &Tracked) -> Result<Tracked, DownloadError> {
    let found = auto.ports.ledger.find(&read.book)?;
    let same = found.filter(|now| now.since == read.since);
    Ok(same.unwrap_or_else(|| read.clone()))
}

/// Whether the book is still on from the turn-on the check read, and the session is still the one
/// it ran for: a chapter id of the old server means nothing on the new one.
fn still_wanted(
    auto: &AutoDownload,
    pass: &Pass,
    tracked: &Tracked,
) -> Result<bool, DownloadError> {
    let same = pass.scope.is_current(&auto.ports.scopes.current());
    let found = auto.ports.ledger.find(&tracked.book)?;
    Ok(same && found.is_some_and(|now| now.since == tracked.since))
}

fn known(auto: &AutoDownload, tracked: &Tracked) -> Result<Known, DownloadError> {
    let seen = match tracked.baseline {
        Baseline::Taken => auto.ports.ledger.seen(tracked)?,
        Baseline::Missing => HashSet::new(),
    };
    let records = auto.downloads.records().of_book(&tracked.book)?;
    let held = records.into_iter().map(|record| record.chapter).collect();
    Ok(Known { seen, held })
}

fn take_back(auto: &AutoDownload, chapters: &[ChapterId]) -> Result<u32, DownloadError> {
    auto.downloads.discard(chapters)?;
    Ok(0)
}

const fn setting_of(found: Option<&Tracked>) -> Setting {
    match found {
        Some(_) => Setting::Enabled,
        None => Setting::Disabled,
    }
}

fn wanted_of(ledger: &dyn Ledger) -> Option<Wanted> {
    let tracked = ledger.tracked().ok()?;
    Some(if tracked.is_empty() {
        Wanted::NotWanted
    } else {
        Wanted::Wanted
    })
}

fn only(all: Vec<Tracked>, book: Option<&BookId>) -> Vec<Tracked> {
    all.into_iter()
        .filter(|each| book.is_none_or(|wanted| *wanted == each.book))
        .collect()
}

fn fresh(last: Option<&Stamp>, age: Option<Duration>, now: &RequestScope) -> bool {
    last.zip(age).is_some_and(|(stamp, limit)| {
        stamp.scope.is_current(now) && stamp.started.elapsed() < limit
    })
}

const fn unlisted(failure: ListingError) -> Outcome {
    match failure {
        ListingError::Offline => Outcome::Offline,
        ListingError::Failed(code) => Outcome::Failed(code),
    }
}

async fn follow(auto: Arc<AutoDownload>, mut signals: Box<dyn SignalWatch>) {
    auto.check_if_stale(STALE_AFTER).await;
    while signals.next().await.is_some() {
        auto.check_if_stale(STALE_AFTER).await;
    }
}

/// The task that follows the signals; dropping it ends the task.
#[derive(Debug)]
pub struct Following(AbortHandle);

impl Drop for Following {
    fn drop(&mut self) {
        self.0.abort();
    }
}
