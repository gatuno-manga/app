//! What the forms of sign-in, sign-up and the challenge share: one submit at a time, and nothing applied after the close.
//!
//! The commands run on the main thread, so the one lock here is held for memory only.

use std::future::Future;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use crate::domain::PortFuture;

/// Where the form is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// No submit runs.
    Idle,
    /// A submit waits for the server. A close drops its answer.
    Asking,
    /// The answer is being applied. A close that comes now is too late to stop it.
    Landing,
    /// The screen is gone.
    Closed,
}

#[derive(Debug)]
struct Work {
    phase: Phase,
    task: Option<AbortHandle>,
}

impl Work {
    fn ask(&mut self, task: AbortHandle) {
        self.phase = Phase::Asking;
        self.task = Some(task);
    }

    /// Whether the answer may be applied: from here a close is too late.
    fn land(&mut self) -> bool {
        let asking = self.phase == Phase::Asking;
        asking.then(|| self.phase = Phase::Landing).is_some()
    }

    /// The submit is over; a closed form stays closed.
    const fn end(&mut self) {
        self.phase = match self.phase {
            Phase::Closed => Phase::Closed,
            _ => Phase::Idle,
        };
    }
}

/// What a form shows.
pub(super) trait Shows: Clone + Default + Send + Sync {
    /// Whether nothing is left to submit, so the state stays.
    fn is_over(&self) -> bool {
        false
    }
}

/// The state of a form and its running submit.
#[derive(Debug)]
pub(super) struct Form<S> {
    state: watch::Sender<S>,
    work: Mutex<Work>,
}

impl<S: Shows> Form<S> {
    pub(super) fn new() -> Self {
        Self::starting_at(S::default())
    }

    pub(super) fn starting_at(state: S) -> Self {
        Self {
            state: watch::Sender::new(state),
            work: Mutex::new(Work {
                phase: Phase::Idle,
                task: None,
            }),
        }
    }

    pub(super) fn state(&self) -> S {
        self.state.borrow().clone()
    }

    pub(super) fn watch(&self) -> watch::Receiver<S> {
        self.state.subscribe()
    }

    fn work(&self) -> MutexGuard<'_, Work> {
        self.work.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a submit may start. The state changes under the lock of `work` only, so it stays
    /// true while the caller holds it.
    fn is_ready(&self, work: &Work) -> bool {
        work.phase == Phase::Idle && !self.state.borrow().is_over()
    }

    /// Shows `state` for a form that was not sent, unless a submit runs, the form is over or the screen is gone.
    pub(super) fn refuse(&self, state: S) {
        let work = self.work();
        let idle = self.is_ready(&work);
        idle.then(|| self.state.send_replace(state));
        drop(work);
    }

    /// Shows `busy` and runs `submit`, unless a submit runs, the form is over or the screen is gone. `submit`
    /// ends with [`Form::settle`].
    pub(super) fn start(
        &self,
        runtime: &Handle,
        (busy, submit): (S, impl Future<Output = ()> + Send + 'static),
    ) {
        let mut work = self.work();
        let idle = self.is_ready(&work);
        idle.then(|| self.state.send_replace(busy));
        idle.then(|| runtime.spawn(submit).abort_handle())
            .into_iter()
            .for_each(|task| work.ask(task));
        drop(work);
    }

    /// Applies an answer with `land`. `None` when the screen was closed first: `land` is dropped
    /// and the answer with it.
    pub(super) async fn land<T>(
        &self,
        land: impl FnOnce() -> PortFuture<'static, T> + Send,
    ) -> Option<T> {
        let lands = self.work().land();
        let landing = lands.then(land)?;
        Some(landing.await)
    }

    /// Ends the submit with `state`, unless the screen is gone.
    pub(super) fn settle(&self, state: S) {
        let mut work = self.work();
        let open = work.phase != Phase::Closed;
        work.end();
        open.then(|| self.state.send_replace(state));
        drop(work);
    }

    /// Ends the submit and ignores every later one. The state stays at what it was.
    pub(super) fn close(&self) {
        let mut work = self.work();
        work.phase = Phase::Closed;
        let task = work.task.take();
        drop(work);
        task.iter().for_each(AbortHandle::abort);
    }
}
