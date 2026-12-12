//! A scripted fake of the `gatuno-device` biometric prompt port (#544).
//!
//! Use it from a `tests/` directory only (see the README): an in-file `#[cfg(test)]` module links
//! a second copy of the trait.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use gatuno_device::{BiometricPrompt, CredentialFallback, PromptOutcome, async_trait};
use tokio::sync::oneshot;

#[derive(Debug)]
enum Step {
    Answer(PromptOutcome),
    Pending(oneshot::Receiver<PromptOutcome>),
}

#[derive(Debug, Default)]
struct State {
    script: VecDeque<Step>,
    calls: Vec<CredentialFallback>,
}

/// A prompt that stays pending until the test releases it.
#[derive(Debug)]
pub struct PendingPrompt(oneshot::Sender<PromptOutcome>);

impl PendingPrompt {
    /// Ends the pending prompt with `outcome`.
    pub fn release(self, outcome: PromptOutcome) {
        // The receiver is gone only when the test dropped the whole device first.
        self.0.send(outcome).unwrap_or_default();
    }
}

/// The port, answering as scripted. With an empty script it answers
/// [`PromptOutcome::Unavailable`].
#[derive(Debug, Default)]
pub struct FakeBiometricPrompt {
    state: Mutex<State>,
}

impl FakeBiometricPrompt {
    /// An empty script.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<T>(&self, action: impl FnOnce(&mut State) -> T) -> T {
        action(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The next unscripted call answers `outcome`.
    pub fn answer(&self, outcome: PromptOutcome) {
        self.with_state(|state| state.script.push_back(Step::Answer(outcome)));
    }

    /// The next unscripted call stays pending until the returned handle is released.
    #[must_use]
    pub fn pending(&self) -> PendingPrompt {
        let (sender, receiver) = oneshot::channel();
        self.with_state(|state| state.script.push_back(Step::Pending(receiver)));
        PendingPrompt(sender)
    }

    /// The `fallback` input of every call, in order.
    #[must_use]
    pub fn calls(&self) -> Vec<CredentialFallback> {
        self.with_state(|state| state.calls.clone())
    }
}

#[async_trait]
impl BiometricPrompt for FakeBiometricPrompt {
    async fn prompt(&self, fallback: CredentialFallback) -> PromptOutcome {
        let step = self.with_state(|state| {
            state.calls.push(fallback);
            state.script.pop_front()
        });
        match step {
            None => PromptOutcome::Unavailable,
            Some(Step::Answer(outcome)) => outcome,
            Some(Step::Pending(receiver)) => receiver.await.unwrap_or(PromptOutcome::Failed),
        }
    }
}
