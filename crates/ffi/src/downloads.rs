//! `UniFFI` bindings of the `gatuno-downloads` crate (#569).
//!
//! What the Worker and the foreground service of the shell ask of the queue: run it until there
//! is nothing left to run ([`Downloads::run_queue`]), stop it ([`Downloads::stop`]), and two
//! watchable values: whether the queue has work ([`QueueWork`], what decides to enqueue the one
//! unique work) and the counts and progress the one notification shows ([`QueueSummary`]). The
//! shell holds no logic; the engine, the retries and the network rules are the crate's.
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

use gatuno_core::ErrorCode;
use gatuno_downloads::{AlreadyRunning, Drained, Engine, Summary, Watch, Work};

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `downloads` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Downloads {
    inner: Arc<gatuno_downloads::Downloads>,
    engine: Arc<Engine>,
    session: Arc<gatuno_session::Session>,
    gate: Gate,
}

impl Downloads {
    /// Builds the object over the crate's own, and the engine that runs the queue.
    pub(crate) fn build(
        gate: Gate,
        wiring: gatuno_downloads::Wiring,
        transfer: gatuno_downloads::TransferWiring,
    ) -> Self {
        let session = Arc::clone(&transfer.session);
        let inner = Arc::new(gatuno_downloads::Downloads::build(wiring));
        let engine = Arc::new(Engine::build(Arc::clone(&inner), transfer));
        Self {
            inner,
            engine,
            session,
            gate,
        }
    }

    /// The engine, for the sign-out and the server change, which cancel it by scope: the ports of
    /// the sign-out sequence take it.
    pub(crate) fn engine(&self) -> Arc<Engine> {
        Arc::clone(&self.engine)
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
        let chapters = summary.chapters;
        Self {
            queued: chapters.queued,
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
    pub async fn run_queue(&self) -> Result<QueueEnd, ErrorCode> {
        let engine = Arc::clone(&self.engine);
        let gate = &self.gate;
        gate.run(drain(engine)).await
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
        let gate = &self.gate;
        gate.run(stopped(engine)).await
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
        let watched = Following::new(self.inner.watch_work(), &self.session);
        gate.subscribe(watched, WorkSink(listener))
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
        let watched = SummaryWatch(Following::new(self.inner.watch_queue(), &self.session));
        let gate = &self.gate;
        gate.subscribe(watched, SummarySink(listener))
    }
}

async fn stopped(engine: Arc<Engine>) -> Result<(), ErrorCode> {
    engine.cancel_and_wait().await;
    Ok(())
}

async fn pause(inner: Arc<gatuno_downloads::Downloads>) -> Result<(), ErrorCode> {
    let paused = inner.pause_active().await;
    paused.map(drop).map_err(|_| ErrorCode::Transient)
}

async fn drain(engine: Arc<Engine>) -> Result<QueueEnd, ErrorCode> {
    let started = engine.scope();
    let ended = engine.drain().await;
    let session = if started.is_current(&engine.scope()) {
        Session::Same
    } else {
        Session::Changed
    };
    Ok(end_of(ended, session))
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
    use super::{AlreadyRunning, Drained, QueueEnd, Session, end_of};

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
struct Following<T> {
    inner: Watch<T>,
    auth: gatuno_session::Watch<gatuno_session::AuthState>,
}

impl<T: Clone + PartialEq + Send + Sync + Default> Following<T> {
    fn new(inner: Watch<T>, session: &gatuno_session::Session) -> Self {
        Self {
            inner,
            auth: session.auth_state(),
        }
    }
}

impl<T: Clone + PartialEq + Send + Sync + Default + 'static> Watched for Following<T> {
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
struct SummaryWatch(Following<Summary>);

impl Watched for SummaryWatch {
    type Value = QueueSummary;

    fn current(&self) -> QueueSummary {
        self.0.current().into()
    }

    async fn changed(&mut self) -> Option<QueueSummary> {
        self.0.changed().await.map(Into::into)
    }
}
