//! `UniFFI` bindings of the `gatuno-downloads` crate (#569).
//!
//! What the Worker and the foreground service of the shell ask of the queue: run it until there
//! is nothing left to run ([`Downloads::run_queue`]), stop it ([`Downloads::stop`]), and two
//! watchable values: whether the queue has work ([`QueueWork`], what decides to enqueue the one
//! unique work) and the counts and progress the one notification shows ([`QueueSummary`]). What the
//! notification says after a run is in the answer of the run ([`QueueRun`], #826): the summary
//! counts every chapter of the user, so it cannot say what a run did. The shell holds no logic; the engine, the retries and the network rules are the crate's.
//!
//! Automatic download of new chapters (#570) is the same object: the value of a book
//! ([`Downloads::set_automatic`], [`Downloads::automatic`]), the check the periodic Worker asks
//! for ([`Downloads::check_new_chapters`]) and the value that says whether that Worker is wanted
//! ([`PeriodicCheck`]). The checks at start, on foreground and when the server is reachable again
//! are Rust's own: the crate follows `device` and `http` itself, so nothing calls it for them.
//!
//! Held chapters are let go while no run is live too, and the files of the done ones are checked at
//! every start (#852): the engine follows the server, the rules and the network by itself, and the
//! work value turns [`Work::Pending`], which the shell already follows.
//!
//! The values are typed: no flag and no message crosses. No variant or field is named like a
//! Kotlin standard type (`List`, `Map`, `Set`, `Result`, `Error`), and no exported object has a
//! `close()` method: the generated code would clash with `Disposable.close()`, so the stop is
//! [`Downloads::stop`].
//!
//! A record has an owner, the guest or a user (#761), and everything here is of the user of the
//! session now: a run works on that user's queue, the values count it, and another user's queue
//! is left as it is until that user is back. A run that the session changes under ends as
//! [`QueueEnd::SessionChanged`], and the Worker runs again for whoever is there.

use std::sync::Arc;

use gatuno_core::{BookId, ErrorCode, UserId};
use gatuno_downloads::{
    AlreadyRunning, AutoDownload, BookOrder, BookQueue, BookQueued, CutShort, DownloadError, Drain,
    Drained, Ended, Engine, Following, Outcome, Owner, Setting, Summary, Wanted, Watch, WholeBook,
    Work,
};

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `downloads` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Downloads {
    inner: Arc<gatuno_downloads::Downloads>,
    engine: Arc<Engine>,
    auto: Arc<AutoDownload>,
    books: BookQueue,
    session: Arc<gatuno_session::Session>,
    gate: Gate,
    /// The task that runs the check of new chapters at start and at each signal; dropped with the
    /// object.
    _following: Following,
    /// The task that checks the files at start and lets held chapters go while no run is live
    /// (#852); dropped with the object.
    _queue: Following,
}

impl Downloads {
    /// Builds the object over the crate's own, and the engine that runs the queue.
    pub(crate) fn build(
        gate: Gate,
        wiring: gatuno_downloads::Wiring,
        (transfer, auto): (
            gatuno_downloads::TransferWiring,
            gatuno_downloads::AutoWiring,
        ),
    ) -> Self {
        let session = Arc::clone(&transfer.session);
        let inner = Arc::new(gatuno_downloads::Downloads::build(wiring));
        let engine = Arc::new(Engine::build(Arc::clone(&inner), transfer));
        let auto = Arc::new(AutoDownload::build(Arc::clone(&inner), auto));
        let books = BookQueue::build(Arc::clone(&inner), Arc::clone(&session));
        // Spawned on the runtime of `Core`, which is entered while the crates are built.
        let following = auto.follow();
        let queue = engine.follow();
        Self {
            inner,
            engine,
            auto,
            books,
            session,
            gate,
            _following: following,
            _queue: queue,
        }
    }

    /// The engine, for the sign-out and the server change, which cancel it by scope: the ports of
    /// the sign-out sequence take it.
    pub(crate) fn engine(&self) -> Arc<Engine> {
        Arc::clone(&self.engine)
    }

    /// The automatic download, for the screen of a book, which shows and changes its value: one
    /// object, so that [`Downloads::subscribe_periodic_check`] hears of the change.
    pub(crate) fn automatic_downloads(&self) -> Arc<AutoDownload> {
        Arc::clone(&self.auto)
    }

    /// The crate's object, for the crates built over it (the reader opens downloaded chapters).
    pub(crate) fn inner(&self) -> Arc<gatuno_downloads::Downloads> {
        Arc::clone(&self.inner)
    }
}

/// How a run of the queue ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueEnd {
    /// No chapter is queued or running any more.
    Drained,
    /// [`Downloads::stop`], a sign-out or a server change stopped it. The shell does not start
    /// another run for it.
    Stopped,
    /// Another run is live; nothing was touched.
    Busy,
    /// The session changed while the run was live (a sign-out, a sign-in, another user): the
    /// run stopped, and the queue of whoever is there now has not been run. The shell runs again.
    SessionChanged,
}

/// Whether a run of the queue is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueRunner {
    /// None is.
    Free,
    /// One is.
    Live,
}

/// What the chapters that ended came to, for the notification a run leaves (`DOWN-C10`).
///
/// It covers what ended since the queue last ended, in this process and this session: a run that
/// was stopped with chapters left, or that ended with some held, is [`QueueOutcome::Empty`], and
/// what it ended is in the answer of the run that ends the queue (#826).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum QueueOutcome {
    /// Nothing to tell: no notification is left.
    Empty,
    /// Every chapter that ended is done.
    Downloaded {
        /// The chapters done.
        chapters: u32,
    },
    /// Some chapters failed.
    SomeFailed {
        /// The chapters that failed.
        failed: u32,
        /// The chapters that ended, done or failed.
        total: u32,
    },
}

impl From<Ended> for QueueOutcome {
    fn from(ended: Ended) -> Self {
        let Ended { done, failed } = ended;
        match (done, failed) {
            (0, 0) => Self::Empty,
            (chapters, 0) => Self::Downloaded { chapters },
            _ => Self::SomeFailed {
                failed,
                total: done.saturating_add(failed),
            },
        }
    }
}

/// The answer of [`Downloads::run_queue`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct QueueRun {
    /// How the run ended.
    pub end: QueueEnd,
    /// What the notification says after it.
    pub outcome: QueueOutcome,
}

/// A book to download whole, as the quick actions of its card ask it (#611).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct BookToDownload {
    /// The book.
    pub book_id: BookId,
    /// The user the card was shown to, none for a guest. The download is theirs or it is not made.
    pub asked_by: Option<UserId>,
}

/// What came of [`Downloads::download_book`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum BookDownload {
    /// Every chapter that is ready is queued, or was.
    Queued,
    /// The server listed fewer chapters than the book has, and those are queued.
    CutShort {
        /// The chapters listed.
        listed: u32,
        /// The chapters the book has.
        total: u32,
    },
    /// Some chapters could not be queued; the others are.
    Incomplete {
        /// How many could not.
        chapters: u32,
    },
    /// The session is not the one of the user who asked: there is nothing to tell whoever is there.
    SessionChanged,
    /// The book was paused or deleted meanwhile: there is nothing to tell.
    Stopped,
}

impl From<BookQueued> for BookDownload {
    fn from(queued: BookQueued) -> Self {
        match queued {
            BookQueued::Whole => Self::Queued,
            BookQueued::CutShort(CutShort { listed, total }) => Self::CutShort { listed, total },
            BookQueued::Incomplete { chapters } => Self::Incomplete { chapters },
            BookQueued::SessionChanged => Self::SessionChanged,
            BookQueued::Stopped => Self::Stopped,
        }
    }
}

const fn code_of(error: DownloadError) -> ErrorCode {
    match error {
        DownloadError::NeedsConnection => ErrorCode::Offline,
        DownloadError::Catalog(code) => code,
        _ => ErrorCode::Transient,
    }
}

/// Whether a book downloads its new chapters by itself (`DOWN-C14`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum AutomaticDownload {
    /// It does not.
    Disabled,
    /// It does.
    Enabled,
}

impl From<Setting> for AutomaticDownload {
    fn from(setting: Setting) -> Self {
        match setting {
            Setting::Disabled => Self::Disabled,
            Setting::Enabled => Self::Enabled,
        }
    }
}

impl From<AutomaticDownload> for Setting {
    fn from(setting: AutomaticDownload) -> Self {
        match setting {
            AutomaticDownload::Disabled => Self::Disabled,
            AutomaticDownload::Enabled => Self::Enabled,
        }
    }
}

/// Whether the periodic check of new chapters is wanted: some book of the user has automatic
/// download on. The shell schedules its `WorkManager` work while it is [`PeriodicCheck::Needed`]
/// and cancels it when it turns [`PeriodicCheck::NotNeeded`] (`DOWN-C17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Enum)]
pub enum PeriodicCheck {
    /// No book has it on.
    #[default]
    NotNeeded,
    /// At least one does.
    Needed,
}

impl From<Wanted> for PeriodicCheck {
    fn from(wanted: Wanted) -> Self {
        match wanted {
            Wanted::NotWanted => Self::NotNeeded,
            Wanted::Wanted => Self::Needed,
        }
    }
}

/// How a check of new chapters ended. The Worker asks again later for none of them but
/// [`CheckEnd::Failed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CheckEnd {
    /// Every book was read.
    Done,
    /// One ran recently.
    Skipped,
    /// Nobody is signed in.
    SignedOut,
    /// No server is set.
    NoServer,
    /// The server cannot be reached: nothing was read, and it is not counted as tried.
    Offline,
    /// The session changed while it ran.
    SessionChanged,
    /// A stop or the end of the budget came first; the books not read go first next time.
    Stopped,
    /// The server answered with a failure, or the store could not be read.
    Failed,
}

impl From<Outcome> for CheckEnd {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Done(_) => Self::Done,
            Outcome::Skipped => Self::Skipped,
            Outcome::SignedOut => Self::SignedOut,
            Outcome::NoServer => Self::NoServer,
            Outcome::Offline => Self::Offline,
            Outcome::SessionChanged => Self::SessionChanged,
            Outcome::Stopped => Self::Stopped,
            Outcome::Failed(_) => Self::Failed,
        }
    }
}

/// What the queue of the user of the session asks of a run: a chapter ready or running is pending
/// work; chapters held by the connection or the network rule are held, which the shell waits out.
#[uniffi::remote(Enum)]
pub enum Work {
    /// Nothing is queued or running.
    Idle,
    /// At least one chapter is ready to start or running.
    Pending,
    /// No chapter is ready, and one waits for the server to be reachable: the shell starts a run
    /// when the system has a connection.
    HeldByConnection,
    /// No chapter is ready, and one waits for the unmetered network its rule asks for: the shell
    /// starts a run when the system has one.
    HeldByNetwork,
}

/// What the one notification shows: the chapters of the queue by state, and the files finished
/// over the files planned of the chapters that are active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct QueueSummary {
    /// Chapters queued, held or not.
    pub queued: u32,
    /// The queued chapters that wait for the server or for the network of their rule: with no
    /// other active, nothing runs and no notification is shown (#852).
    pub held: u32,
    /// Chapters being transferred.
    pub running: u32,
    /// Chapters paused.
    pub paused: u32,
    /// Chapters failed.
    pub failed: u32,
    /// Chapters done.
    pub done: u32,
    /// Files finished, of the chapters queued and running.
    pub files_finished: u32,
    /// Files planned, of the chapters queued and running.
    pub files_planned: u32,
}

impl From<Summary> for QueueSummary {
    fn from(summary: Summary) -> Self {
        let (chapters, held) = (summary.chapters, summary.held);
        Self {
            queued: chapters.queued,
            held: held.unmetered_network.saturating_add(held.connection),
            running: chapters.running,
            paused: chapters.paused,
            failed: chapters.failed,
            done: chapters.done,
            files_finished: summary.progress.finished(),
            files_planned: summary.progress.planned(),
        }
    }
}

#[uniffi::export]
impl Downloads {
    /// Runs the queue until no chapter is queued or running, and returns after its transfers
    /// are gone. It runs on the runtime of `Core`, and a caller that is cancelled does not end
    /// it: [`Downloads::stop`] does.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn run_queue(&self) -> Result<QueueRun, ErrorCode> {
        let engine = Arc::clone(&self.engine);
        let gate = &self.gate;
        gate.run(drain(engine)).await
    }

    /// Whether a run of the queue is live now: the Worker that finds one leaves its notification
    /// alone. A run may still begin or end right after; [`QueueEnd::Busy`] is the answer that holds.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn queue_runner(&self) -> Result<QueueRunner, ErrorCode> {
        let gate = &self.gate;
        gate.enter()?;
        let live = self.engine.is_live().then_some(QueueRunner::Live);
        Ok(live.unwrap_or(QueueRunner::Free))
    }

    /// Stops the run of the queue, if one is live, and returns at once. Transfers in flight
    /// are dropped with their temporary files, and [`Downloads::run_queue`] returns
    /// [`QueueEnd::Stopped`]. The shell calls it when its Worker or service is cancelled.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn stop(&self) -> Result<(), ErrorCode> {
        let gate = &self.gate;
        gate.enter()?;
        self.auto.stop();
        self.engine.cancel(&self.engine.scope());
        Ok(())
    }

    /// [`Downloads::stop`], then waits until no run is live: no transfer is left and the next
    /// run may start. What the shell calls to cancel its Worker and service and wait for the
    /// result (step 6 of the server change).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn stop_and_wait(&self) -> Result<(), ErrorCode> {
        let engine = Arc::clone(&self.engine);
        let auto = Arc::clone(&self.auto);
        let gate = &self.gate;
        gate.run(stopped(engine, auto)).await
    }

    /// Pauses every chapter that is queued or running: what cancelling the notification does.
    /// The files a chapter finished stay, and a run in progress ends by itself when the queue
    /// has no work.
    ///
    /// # Errors
    ///
    /// The code of the gate, or `Transient` when the store could not be written.
    pub async fn pause_all(&self) -> Result<(), ErrorCode> {
        let inner = Arc::clone(&self.inner);
        let gate = &self.gate;
        gate.run(pause(inner)).await
    }

    /// Downloads a whole book for a caller that shows no chapters (#611): every ready chapter the
    /// server lists is queued (`DOWN-C3`). It runs on the runtime of `Core`, so a caller that is
    /// cancelled, as a screen that closes, does not end it. A pause or a delete of the book that
    /// comes after this call stops it. A guest downloads as a user does (`DOWN-G6`).
    ///
    /// # Errors
    ///
    /// The code of the gate; `Offline` when the server cannot be reached (`DOWN-O2`), or the code
    /// the chapter list failed with. Nothing is queued then.
    pub async fn download_book(&self, wanted: BookToDownload) -> Result<BookDownload, ErrorCode> {
        let gate = &self.gate;
        gate.enter()?;
        let order = self.books.begin(WholeBook {
            book: wanted.book_id,
            asked_by: Owner::of(wanted.asked_by.as_ref()),
        });
        gate.run(queue_whole(order)).await
    }

    /// Tells `listener` whether the queue has work now and then each change, until the
    /// subscription is cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_queue_work(
        &self,
        listener: Arc<dyn QueueWorkListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let gate = &self.gate;
        let watched = Followed::new(self.inner.watch_work(), &self.session);
        gate.subscribe(watched, WorkSink(listener))
    }

    /// Whether a book downloads its new chapters by itself (`DOWN-C14`).
    ///
    /// # Errors
    ///
    /// The code of the gate, or `Transient` when the store could not be read.
    pub async fn automatic(&self, book: BookId) -> Result<AutomaticDownload, ErrorCode> {
        let auto = Arc::clone(&self.auto);
        let gate = &self.gate;
        gate.run(read_setting(auto, book)).await
    }

    /// Sets whether a book downloads its new chapters by itself. Turning it on downloads
    /// nothing: the chapters that exist then are recorded as already seen, now when the server
    /// answers and at the next check when it does not (`DOWN-C14`).
    ///
    /// # Errors
    ///
    /// The code of the gate, or `Transient` when the store could not be written.
    pub async fn set_automatic(
        &self,
        book: BookId,
        setting: AutomaticDownload,
    ) -> Result<(), ErrorCode> {
        let auto = Arc::clone(&self.auto);
        let gate = &self.gate;
        gate.run(write_setting(auto, (book, setting.into()))).await
    }

    /// The check of new chapters the periodic Worker runs: every book with automatic download
    /// on, least recently checked first, within a budget of 8 minutes (`DOWN-C17`). It does
    /// nothing when nobody is signed in or no server is set, and nothing while the server cannot
    /// be reached, which does not count as tried (`DOWN-O5`). [`Downloads::stop`] ends it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub async fn check_new_chapters(&self) -> Result<CheckEnd, ErrorCode> {
        let auto = Arc::clone(&self.auto);
        let gate = &self.gate;
        gate.run(checked(auto)).await
    }

    /// Stops the check of new chapters, if one is live, and returns at once: it ends before the
    /// next book, with [`CheckEnd::Stopped`]. The queue of downloads keeps running; the shell
    /// calls it when its periodic Worker is cancelled or timed out.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn stop_check(&self) -> Result<(), ErrorCode> {
        let gate = &self.gate;
        gate.enter()?;
        self.auto.stop();
        Ok(())
    }

    /// Tells `listener` whether the periodic check is wanted now and then each change, until the
    /// subscription is cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_periodic_check(
        &self,
        listener: Arc<dyn PeriodicCheckListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = PeriodicWatch(Followed::new(self.auto.watch_wanted(), &self.session));
        let gate = &self.gate;
        gate.subscribe(watched, PeriodicSink(listener))
    }

    /// Tells `listener` the summary of the queue now and then each change, until the
    /// subscription is cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_queue_summary(
        &self,
        listener: Arc<dyn QueueSummaryListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = SummaryWatch(Followed::new(self.inner.watch_queue(), &self.session));
        let gate = &self.gate;
        gate.subscribe(watched, SummarySink(listener))
    }
}

async fn stopped(engine: Arc<Engine>, auto: Arc<AutoDownload>) -> Result<(), ErrorCode> {
    auto.stop();
    engine.cancel_and_wait().await;
    Ok(())
}

/// The read is of the store, so it is off the thread of the caller.
async fn read_setting(
    auto: Arc<AutoDownload>,
    book: BookId,
) -> Result<AutomaticDownload, ErrorCode> {
    let read = tokio::task::spawn_blocking(move || auto.setting(&book)).await;
    let found = read.map_err(|_| ErrorCode::Transient)?;
    found.map(Into::into).map_err(|_| ErrorCode::Transient)
}

async fn write_setting(
    auto: Arc<AutoDownload>,
    (book, setting): (BookId, Setting),
) -> Result<(), ErrorCode> {
    let written = auto.set(&book, setting).await;
    written.map_err(|_| ErrorCode::Transient)
}

async fn checked(auto: Arc<AutoDownload>) -> Result<CheckEnd, ErrorCode> {
    Ok(auto
        .check_within(gatuno_downloads::WORKER_BUDGET)
        .await
        .into())
}

async fn pause(inner: Arc<gatuno_downloads::Downloads>) -> Result<(), ErrorCode> {
    let paused = inner.pause_active().await;
    paused.map(drop).map_err(|_| ErrorCode::Transient)
}

async fn queue_whole(order: BookOrder) -> Result<BookDownload, ErrorCode> {
    let queued = order.carry_out().await;
    queued.map(Into::into).map_err(code_of)
}

async fn drain(engine: Arc<Engine>) -> Result<QueueRun, ErrorCode> {
    let started = engine.scope();
    let drained = engine.drain().await;
    let session = if started.is_current(&engine.scope()) {
        Session::Same
    } else {
        Session::Changed
    };
    Ok(run_of(drained, session))
}

/// What a drain did, for the shell; a run that found another live did nothing.
fn run_of(drained: Result<Drain, AlreadyRunning>, session: Session) -> QueueRun {
    QueueRun {
        end: end_of(drained.map(|run| run.how), session),
        outcome: drained.map(|run| run.ended).unwrap_or_default().into(),
    }
}

/// How a drain ended, for the shell: a cancel is a stop when the session is the one the run
/// started in, and a changed session when it is not.
const fn end_of(ended: Result<Drained, AlreadyRunning>, session: Session) -> QueueEnd {
    match (ended, session) {
        (Ok(Drained::Idle), _) => QueueEnd::Drained,
        (Ok(Drained::Cancelled), Session::Same) => QueueEnd::Stopped,
        (Ok(Drained::Cancelled), Session::Changed) => QueueEnd::SessionChanged,
        (Err(AlreadyRunning), _) => QueueEnd::Busy,
    }
}

/// Whether the session at the end of a run is the one it started in.
#[derive(Debug, Clone, Copy)]
enum Session {
    Same,
    Changed,
}

#[cfg(test)]
mod tests {
    use gatuno_core::ErrorCode;

    use super::{
        AlreadyRunning, BookDownload, BookQueued, CutShort, DownloadError, Drain, Drained, Ended,
        QueueEnd, QueueOutcome, QueueRun, Session, code_of, end_of, run_of,
    };

    #[test]
    fn a_whole_book_answers_what_came_of_it_and_the_code_it_failed_with() {
        let cut = BookQueued::CutShort(CutShort {
            listed: 200,
            total: 250,
        });
        let told = BookDownload::CutShort {
            listed: 200,
            total: 250,
        };
        assert_eq!(BookDownload::from(cut), told);
        assert_eq!(code_of(DownloadError::NeedsConnection), ErrorCode::Offline);
        let refused = DownloadError::Catalog(ErrorCode::TooManyRequests);
        assert_eq!(code_of(refused), ErrorCode::TooManyRequests);
        assert_eq!(code_of(DownloadError::UnknownChapter), ErrorCode::Transient);
    }

    #[test]
    fn the_outcome_says_what_ended_and_is_empty_when_nothing_did() {
        let outcome = |done, failed| QueueOutcome::from(Ended { done, failed });
        assert_eq!(outcome(0, 0), QueueOutcome::Empty);
        assert_eq!(outcome(3, 0), QueueOutcome::Downloaded { chapters: 3 });
        let failed = |failed, total| QueueOutcome::SomeFailed { failed, total };
        assert_eq!(outcome(0, 1), failed(1, 1));
        assert_eq!(outcome(2, 1), failed(1, 3));
    }

    #[test]
    fn a_run_answers_its_end_and_its_outcome_and_a_busy_one_has_nothing_to_tell() {
        let drained = Drain {
            how: Drained::Idle,
            ended: Ended { done: 1, failed: 0 },
        };
        let told = QueueRun {
            end: QueueEnd::Drained,
            outcome: QueueOutcome::Downloaded { chapters: 1 },
        };
        assert_eq!(run_of(Ok(drained), Session::Same), told);
        let busy = QueueRun {
            end: QueueEnd::Busy,
            outcome: QueueOutcome::Empty,
        };
        assert_eq!(run_of(Err(AlreadyRunning), Session::Same), busy);
    }

    #[test]
    fn a_cancel_is_a_stop_in_the_same_session_and_a_changed_session_in_another() {
        assert_eq!(
            end_of(Ok(Drained::Cancelled), Session::Same),
            QueueEnd::Stopped
        );
        assert_eq!(
            end_of(Ok(Drained::Cancelled), Session::Changed),
            QueueEnd::SessionChanged
        );
    }

    #[test]
    fn a_drained_queue_and_a_busy_run_do_not_depend_on_the_session() {
        assert_eq!(
            end_of(Ok(Drained::Idle), Session::Changed),
            QueueEnd::Drained
        );
        assert_eq!(end_of(Err(AlreadyRunning), Session::Same), QueueEnd::Busy);
    }
}

/// Who is told whether the queue has work. A call returns at once and never calls the accessor
/// of `Core`.
#[uniffi::export(with_foreign)]
pub trait QueueWorkListener: Send + Sync + std::fmt::Debug {
    /// The value: the current one first, then each change.
    fn value(&self, work: Work) -> Result<(), ListenerFailure>;
    /// The value is gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// Who is told whether the periodic check is wanted. A call returns at once and never calls the
/// accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait PeriodicCheckListener: Send + Sync + std::fmt::Debug {
    /// The value: the current one first, then each change.
    fn value(&self, wanted: PeriodicCheck) -> Result<(), ListenerFailure>;
    /// The value is gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// Who is told the summary of the queue. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait QueueSummaryListener: Send + Sync + std::fmt::Debug {
    /// The summary: the current one first, then each change.
    fn value(&self, summary: QueueSummary) -> Result<(), ListenerFailure>;
    /// The summary is gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

struct WorkSink(Arc<dyn QueueWorkListener>);

impl Listener for WorkSink {
    type Value = Work;

    fn value(&self, value: Work) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

struct PeriodicSink(Arc<dyn PeriodicCheckListener>);

impl Listener for PeriodicSink {
    type Value = PeriodicCheck;

    fn value(&self, value: PeriodicCheck) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

struct SummarySink(Arc<dyn QueueSummaryListener>);

impl Listener for SummarySink {
    type Value = QueueSummary;

    fn value(&self, value: QueueSummary) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// A watch of the queue that also reads its value again when the user of the session changes:
/// the records it counts are the user's, and a sign-out writes none.
struct Followed<T> {
    inner: Watch<T>,
    auth: gatuno_session::Watch<gatuno_session::AuthState>,
}

impl<T: Clone + PartialEq + Send + Sync + Default> Followed<T> {
    fn new(inner: Watch<T>, session: &gatuno_session::Session) -> Self {
        Self {
            inner,
            auth: session.auth_state(),
        }
    }
}

impl<T: Clone + PartialEq + Send + Sync + Default + 'static> Watched for Followed<T> {
    type Value = T;

    fn current(&self) -> T {
        self.inner.current()
    }

    async fn changed(&mut self) -> Option<T> {
        tokio::select! {
            value = self.inner.changed() => value,
            state = self.auth.changed() => state.map(|_| self.inner.current()),
        }
    }
}

/// The summary watch, converted to what crosses.
struct SummaryWatch(Followed<Summary>);

impl Watched for SummaryWatch {
    type Value = QueueSummary;

    fn current(&self) -> QueueSummary {
        self.0.current().into()
    }

    async fn changed(&mut self) -> Option<QueueSummary> {
        self.0.changed().await.map(Into::into)
    }
}

/// The periodic-check watch, converted to what crosses.
struct PeriodicWatch(Followed<Wanted>);

impl Watched for PeriodicWatch {
    type Value = PeriodicCheck;

    fn current(&self) -> PeriodicCheck {
        self.0.current().into()
    }

    async fn changed(&mut self) -> Option<PeriodicCheck> {
        self.0.changed().await.map(Into::into)
    }
}
