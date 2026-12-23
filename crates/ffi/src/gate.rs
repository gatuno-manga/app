//! The one gate every exported command and subscription passes through (#380).
//!
//! `Core` creates one [`Gate`] and hands a clone to every object. An async command runs through
//! [`Gate::run`], which lets it finish whatever happens to its caller, or through
//! [`Gate::run_cancellable`], which stops it with its caller; a synchronous one calls
//! [`Gate::enter`] first; a subscription to a watchable value starts through
//! [`Gate::subscribe`]; `gate_guard.rs` fails on an exported method that does none of these. A
//! state that refuses everything (the "changing server" state of #554) is added here, so no
//! other ffi file changes.

use std::future::Future;
use std::panic::resume_unwind;
use std::sync::{Arc, OnceLock};

use gatuno_core::ErrorCode;
use tokio::runtime::Handle;
use tokio::task::{JoinError, JoinHandle};

use crate::stream::{self, Listener, Subscription, Watched};

/// The gate and the runtime the commands run on.
#[derive(Debug, Clone)]
pub struct Gate {
    /// Set once: the code every later command fails with.
    refusal: Arc<OnceLock<ErrorCode>>,
    runtime: Handle,
}

impl Gate {
    /// An open gate over the runtime of `Core`.
    #[must_use]
    pub fn new(runtime: Handle) -> Self {
        Self {
            refusal: Arc::new(OnceLock::new()),
            runtime,
        }
    }

    /// Closes the gate for good: every later command fails with `code`.
    pub fn refuse(&self, code: ErrorCode) {
        // The first refusal stays: the state is terminal.
        self.refusal.get_or_init(|| code);
    }

    /// Lets a synchronous command in.
    ///
    /// # Errors
    ///
    /// The code of the refusing state.
    pub fn enter(&self) -> Result<(), ErrorCode> {
        self.refusal.get().copied().map_or(Ok(()), Err)
    }

    /// Lets an async command in and runs it on the runtime of `Core`, whatever executor polls
    /// the caller.
    ///
    /// # Errors
    ///
    /// The gate's code, converted to the command's error, or the command's own error. A
    /// command cancelled because the runtime stopped is `Transient`.
    pub async fn run<T, E, F>(&self, command: F) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<ErrorCode> + Send + 'static,
        F: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.enter()?;
        answer_of(self.runtime.spawn(command).await)
    }

    /// [`Gate::run`] for a command that is useless without its caller: dropping the returned
    /// future, as a cancelled Kotlin call does, aborts the command. A command that writes must
    /// hold no await between the writes that belong together.
    ///
    /// # Errors
    ///
    /// As [`Gate::run`].
    pub async fn run_cancellable<T, E, F>(&self, command: F) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<ErrorCode> + Send + 'static,
        F: Future<Output = Result<T, E>> + Send + 'static,
    {
        self.enter()?;
        let mut task = AbortOnDrop(self.runtime.spawn(command));
        answer_of((&mut task.0).await)
    }

    /// Lets a subscription in and starts it on the runtime of `Core`: `listener` is told the
    /// current value of `watched` and then its changes (`stream.rs`). A subscription that
    /// started goes on when the gate closes later.
    ///
    /// # Errors
    ///
    /// The code of the refusing state; the listener is never called then.
    pub fn subscribe<W, L>(&self, watched: W, listener: L) -> Result<Arc<Subscription>, ErrorCode>
    where
        W: Watched,
        L: Listener<Value = W::Value>,
    {
        self.enter()?;
        Ok(stream::subscribe(&self.runtime, watched, listener))
    }
}

/// Aborts its task when dropped. A task that has ended is not touched.
struct AbortOnDrop<T>(JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn answer_of<T, E: From<ErrorCode>>(joined: Result<Result<T, E>, JoinError>) -> Result<T, E> {
    match joined {
        Ok(answer) => answer,
        // A panic unwinds on into UniFFI, which reports it to Kotlin.
        Err(failure) if failure.is_panic() => resume_unwind(failure.into_panic()),
        Err(_) => Err(ErrorCode::Transient.into()),
    }
}

#[cfg(test)]
mod tests {
    use std::future::Future;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use gatuno_core::ErrorCode;
    use tokio::runtime::{Builder, Runtime};
    use tokio::sync::oneshot;
    use tokio::task::JoinHandle;

    use super::Gate;

    fn runtime() -> Runtime {
        Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .unwrap()
    }

    async fn seven() -> Result<u8, ErrorCode> {
        std::future::ready(Ok(7)).await
    }

    async fn note(ran: Arc<AtomicBool>) -> Result<(), ErrorCode> {
        ran.store(true, Ordering::SeqCst);
        std::future::ready(Ok(())).await
    }

    #[test]
    fn an_open_gate_runs_the_command_on_its_runtime() {
        let runtime = runtime();
        let gate = Gate::new(runtime.handle().clone());
        assert_eq!(runtime.block_on(gate.run(seven())), Ok::<_, ErrorCode>(7));
        assert_eq!(gate.enter(), Ok(()));
    }

    async fn unwinding() -> Result<u8, ErrorCode> {
        std::future::ready(()).await;
        std::panic::resume_unwind(Box::new("gatuno-probe"))
    }

    /// The gate must not turn a panic into an error code: the bindings report the unwinding
    /// to Kotlin as an exception. Run it with `--release` after a change to `[profile.release]`
    /// (#648), to see the optimised build unwind too. It cannot see `panic = "abort"`, which
    /// cargo ignores for a test: `just rust-check-unwind` rejects that.
    #[test]
    fn a_panic_in_a_command_unwinds_out_of_the_gate() {
        let runtime = runtime();
        let gate = Gate::new(runtime.handle().clone());
        let call = AssertUnwindSafe(|| runtime.block_on(gate.run(unwinding())));
        let payload = catch_unwind(call).map(|_| ()).unwrap_err();
        assert_eq!(payload.downcast_ref::<&str>(), Some(&"gatuno-probe"));
    }

    trait Command: Future<Output = Result<(), ErrorCode>> + Send + 'static {}
    impl<F: Future<Output = Result<(), ErrorCode>> + Send + 'static> Command for F {}

    /// Sends on `started`, waits, and sends on `finished` unless it is aborted first.
    async fn waiting(
        started: oneshot::Sender<()>,
        finished: oneshot::Sender<()>,
    ) -> Result<(), ErrorCode> {
        started.send(()).ok();
        tokio::time::sleep(Duration::from_millis(100)).await;
        finished.send(()).ok();
        Ok(())
    }

    type Caller = JoinHandle<Result<(), ErrorCode>>;

    async fn kept(gate: Gate, command: impl Command) -> Result<(), ErrorCode> {
        gate.run(command).await
    }

    async fn dropped(gate: Gate, command: impl Command) -> Result<(), ErrorCode> {
        gate.run_cancellable(command).await
    }

    /// Whether the command of `caller` still finishes after the caller is dropped.
    async fn finishes_after_abort(
        caller: Caller,
        running: oneshot::Receiver<()>,
        done: oneshot::Receiver<()>,
    ) -> bool {
        running.await.unwrap();
        caller.abort();
        done.await.is_ok()
    }

    fn timed_runtime() -> Runtime {
        Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .unwrap()
    }

    #[test]
    fn a_dropped_caller_leaves_a_command_of_run_to_finish() {
        let runtime = timed_runtime();
        let gate = Gate::new(runtime.handle().clone());
        let (started, running) = oneshot::channel();
        let (finished, done) = oneshot::channel();
        let caller = runtime.spawn(kept(gate, waiting(started, finished)));
        assert!(runtime.block_on(finishes_after_abort(caller, running, done)));
    }

    #[test]
    fn a_dropped_caller_stops_a_cancellable_command() {
        let runtime = timed_runtime();
        let gate = Gate::new(runtime.handle().clone());
        let (started, running) = oneshot::channel();
        let (finished, done) = oneshot::channel();
        let caller = runtime.spawn(dropped(gate, waiting(started, finished)));
        assert!(!runtime.block_on(finishes_after_abort(caller, running, done)));
    }

    #[test]
    fn a_refusing_state_fails_every_command_and_runs_none() {
        let runtime = runtime();
        let gate = Gate::new(runtime.handle().clone());
        let ran = Arc::new(AtomicBool::new(false));
        gate.refuse(ErrorCode::ChangingServer);
        gate.refuse(ErrorCode::Offline);
        let answer = runtime.block_on(gate.run(note(Arc::clone(&ran))));
        assert_eq!(answer, Err(ErrorCode::ChangingServer));
        assert_eq!(gate.enter(), Err(ErrorCode::ChangingServer));
        assert!(!ran.load(Ordering::SeqCst));
    }
}
