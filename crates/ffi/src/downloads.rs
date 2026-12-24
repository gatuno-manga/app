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
//! A queue is not yet owned by a user (a record has no owner). A run therefore refuses to go on
//! under another user than the one a run started for: a queue that ran for a signed-in user does
//! not continue as a guest after a sign-out ([`QueueEnd::SessionChanged`]).

use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{ErrorCode, UserId};
use gatuno_downloads::{AlreadyRunning, Drained, Engine, Summary, Watch, Work};

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `downloads` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Downloads {
    inner: Arc<gatuno_downloads::Downloads>,
    engine: Arc<Engine>,
    owner: Arc<Owner>,
    gate: Gate,
}

impl Downloads {
    /// Builds the object over the crate's own, and the engine that runs the queue.
    pub(crate) fn build(
        gate: Gate,
        wiring: gatuno_downloads::Wiring,
        transfer: gatuno_downloads::TransferWiring,
    ) -> Self {
        let inner = Arc::new(gatuno_downloads::Downloads::build(wiring));
        let engine = Arc::new(Engine::build(Arc::clone(&inner), transfer));
        Self {
            inner,
            engine,
            owner: Arc::new(Owner::default()),
            gate,
        }
    }

    /// The engine, for the sign-out and the server change, which cancel it by scope: #555 passes
    /// it to its ports.
    #[expect(
        dead_code,
        reason = "the sign-out sequence of #555 takes the engine here"
    )]
    pub(crate) fn engine(&self) -> Arc<Engine> {
        Arc::clone(&self.engine)
    }
}

/// Whose queue the runs of this process are: the user the first run started for, when it was a
/// signed-in user. A guest queue is adopted by whoever signs in; a user's queue is not continued
/// under any other scope.
#[derive(Debug, Default)]
struct Owner(Mutex<Option<UserId>>);

impl Owner {
    /// Whether a run may start under `user` now, and records it when it may.
    fn admit(&self, user: Option<&UserId>) -> bool {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let owner = held.take();
        let allowed = owner.as_ref().is_none_or(|owner| user == Some(owner));
        *held = owner.or_else(|| user.cloned());
        allowed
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
    /// The queue belongs to another user than the signed-in one, or to nobody after a sign-out:
    /// nothing was started.
    SessionChanged,
}

/// Whether the queue has chapters to run: queued, held or not, or running.
#[uniffi::remote(Enum)]
pub enum Work {
    /// Nothing is queued or running.
    Idle,
    /// At least one chapter is queued or running.
    Pending,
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
        let (engine, owner) = (Arc::clone(&self.engine), Arc::clone(&self.owner));
        let gate = &self.gate;
        gate.run(drain(engine, owner)).await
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
        gate.subscribe(self.inner.watch_work(), WorkSink(listener))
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
        let watched = SummaryWatch(self.inner.watch_queue());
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

async fn drain(engine: Arc<Engine>, owner: Arc<Owner>) -> Result<QueueEnd, ErrorCode> {
    let scope = engine.scope();
    if !owner.admit(scope.user_id()) {
        return Ok(QueueEnd::SessionChanged);
    }
    Ok(match engine.drain().await {
        Ok(Drained::Idle) => QueueEnd::Drained,
        Ok(Drained::Cancelled) => QueueEnd::Stopped,
        Err(AlreadyRunning) => QueueEnd::Busy,
    })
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

impl Watched for Watch<Work> {
    type Value = Work;

    fn current(&self) -> Work {
        Self::current(self)
    }

    async fn changed(&mut self) -> Option<Work> {
        Self::changed(self).await
    }
}

/// The summary watch, converted to what crosses.
struct SummaryWatch(Watch<Summary>);

impl Watched for SummaryWatch {
    type Value = QueueSummary;

    fn current(&self) -> QueueSummary {
        self.0.current().into()
    }

    async fn changed(&mut self) -> Option<QueueSummary> {
        self.0.changed().await.map(Into::into)
    }
}

#[cfg(test)]
#[path = "downloads_tests.rs"]
mod tests;
