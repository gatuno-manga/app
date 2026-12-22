//! The one gate every exported command and subscription passes through (#380).
//!
//! `Core` creates one [`Gate`] and hands a clone to every object. An async command runs through
//! [`Gate::run`], a synchronous one calls [`Gate::enter`] first; `gate_guard.rs` fails on an
//! exported method that does neither. A state that refuses everything (the "changing server"
//! state of #554) is added here, so no other ffi file changes.

use std::future::Future;
use std::panic::resume_unwind;
use std::sync::{Arc, OnceLock};

use gatuno_core::ErrorCode;
use tokio::runtime::Handle;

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
        match self.runtime.spawn(command).await {
            Ok(answer) => answer,
            // A panic unwinds on into UniFFI, which reports it to Kotlin.
            Err(failure) if failure.is_panic() => resume_unwind(failure.into_panic()),
            Err(_) => Err(ErrorCode::Transient.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use gatuno_core::ErrorCode;
    use tokio::runtime::{Builder, Runtime};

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
