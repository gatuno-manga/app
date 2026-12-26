//! The device capability crate: the biometric prompt port, the prompt gate and four watchable
//! values (#544).
//!
//! The shell supplies three of them (lifecycle, network, "device can authenticate") through
//! the `set_*` entries; the gate sets the fourth ("prompt showing"). The crate holds no
//! feature rule: when to prompt and what a lifecycle change means belong to higher crates.

mod prompt;
#[cfg(feature = "test-support")]
mod test_support;
mod values;

use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

/// Re-exported so an implementation of the port (a fake in a test) needs no dependency of its own.
pub use async_trait::async_trait;
pub use prompt::{BiometricPrompt, PromptOutcome};
#[cfg(feature = "test-support")]
pub use test_support::{Closing, HeldClosing};
pub use values::{
    AppState, CanAuthenticate, CredentialFallback, ElapsedRealtime, Lifecycle, Network,
    NetworkKind, PromptShowing, StartValues, Watch,
};

type Outcome = watch::Receiver<Option<PromptOutcome>>;

/// The open prompt: where its outcome will be, and what it accepts.
#[derive(Debug, Clone)]
struct Open {
    outcome: Outcome,
    fallback: CredentialFallback,
}

impl Open {
    /// Whether its outcome answers a request for `asked`. A prompt that accepts the screen lock
    /// proves nothing to a request for a biometric.
    const fn answers(&self, asked: CredentialFallback) -> bool {
        matches!(
            (self.fallback, asked),
            (CredentialFallback::Denied, _) | (_, CredentialFallback::Allowed)
        )
    }
}

/// What the gate and the task it spawns share.
#[derive(Debug)]
struct Shared {
    port: Arc<dyn BiometricPrompt>,
    open: Mutex<Option<Open>>,
    showing: watch::Sender<PromptShowing>,
    /// Requests that joined the open prompt; a test waits on it instead of sleeping.
    #[cfg(feature = "test-support")]
    joiners: watch::Sender<usize>,
    /// Lets a test hold a prompt between freeing the slot and telling that none shows.
    #[cfg(feature = "test-support")]
    closing: Closing,
}

/// Opens at most one prompt at a time and exposes whether one is showing.
#[derive(Debug)]
struct Gate {
    shared: Arc<Shared>,
}

/// The port call and what follows it, as the one future the gate spawns. The outcome is sent
/// last, so a waiter that sees it also sees "not showing" and a free gate.
async fn run_prompt(
    shared: Arc<Shared>,
    fallback: CredentialFallback,
    sender: watch::Sender<Option<PromptOutcome>>,
) {
    let outcome = shared.port.prompt(fallback).await;
    shared.close();
    sender.send_replace(Some(outcome));
}

/// The outcome of the prompt behind `open`; a prompt that vanished without one failed.
async fn outcome_of(mut outcome: Outcome) -> PromptOutcome {
    let waited = outcome.wait_for(Option::is_some).await;
    waited.map_or(PromptOutcome::Failed, |done| {
        done.unwrap_or(PromptOutcome::Failed)
    })
}

impl Shared {
    fn open_new(
        self: &Arc<Self>,
        slot: &mut Option<Open>,
        fallback: CredentialFallback,
    ) -> Outcome {
        let (sender, outcome) = watch::channel(None);
        *slot = Some(Open {
            outcome: outcome.clone(),
            fallback,
        });
        self.showing.send_replace(PromptShowing::Showing);
        #[cfg(feature = "test-support")]
        self.joiners.send_replace(0);
        tokio::spawn(run_prompt(Arc::clone(self), fallback, sender));
        outcome
    }

    /// Frees the gate. "Not showing" is told under the lock of the slot: told after it, it could
    /// come after the "showing" of a prompt that opened in between, which would then be hidden.
    fn close(&self) {
        let mut slot = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        slot.take();
        #[cfg(feature = "test-support")]
        self.closing.wait();
        self.showing.send_replace(PromptShowing::NotShowing);
        drop(slot);
    }

    /// Counts a request that joined the open prompt, for the tests.
    #[cfg(feature = "test-support")]
    fn note_joiner(&self) {
        self.joiners
            .send_modify(|joined| *joined = joined.saturating_add(1));
    }

    #[cfg(not(feature = "test-support"))]
    #[expect(clippy::unused_self, reason = "the counter exists only for the tests")]
    const fn note_joiner(&self) {}

    /// Where the outcome of this request will be; `None` when the open prompt does not answer
    /// it. One lock covers the look and the opening, so no prompt can open in between.
    fn join_or_open(self: &Arc<Self>, fallback: CredentialFallback) -> Option<Outcome> {
        let mut slot = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        slot.clone().map_or_else(
            || Some(self.open_new(&mut slot, fallback)),
            |open| self.join(open, fallback),
        )
    }

    /// Where the outcome of a prompt nobody opened before will be; `None` while one is open.
    fn open_alone(self: &Arc<Self>, fallback: CredentialFallback) -> Option<Outcome> {
        let mut slot = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let free = slot.is_none();
        let opened = free.then(|| self.open_new(&mut slot, fallback));
        drop(slot);
        opened
    }

    /// The outcome of the open prompt, when it answers a request for `fallback`.
    fn join(&self, open: Open, fallback: CredentialFallback) -> Option<Outcome> {
        let answers = open.answers(fallback);
        answers.then(|| self.note_joiner());
        answers.then_some(open.outcome)
    }
}

impl Gate {
    fn new(port: Arc<dyn BiometricPrompt>) -> Self {
        Self {
            shared: Arc::new(Shared {
                port,
                open: Mutex::new(None),
                showing: watch::Sender::new(PromptShowing::NotShowing),
                #[cfg(feature = "test-support")]
                joiners: watch::Sender::new(0),
                #[cfg(feature = "test-support")]
                closing: Closing::default(),
            }),
        }
    }

    /// Joins the open prompt, opens one, or answers busy. The port call runs on its own task, so it
    /// finishes whatever happens to the callers waiting on it.
    async fn request(&self, fallback: CredentialFallback) -> PromptOutcome {
        match self.shared.join_or_open(fallback) {
            Some(outcome) => outcome_of(outcome).await,
            None => PromptOutcome::Busy,
        }
    }

    /// Opens a prompt or answers busy; it joins none.
    async fn request_new(&self, fallback: CredentialFallback) -> PromptOutcome {
        match self.shared.open_alone(fallback) {
            Some(outcome) => outcome_of(outcome).await,
            None => PromptOutcome::Busy,
        }
    }
}

/// The device capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Device {
    gate: Gate,
    lifecycle: watch::Sender<Lifecycle>,
    network: watch::Sender<Network>,
    can_authenticate: watch::Sender<CanAuthenticate>,
}

impl Device {
    /// Builds the object over the shell's port and the values it supplies at start.
    #[must_use]
    pub fn build(port: Arc<dyn BiometricPrompt>, start: StartValues) -> Self {
        Self {
            gate: Gate::new(port),
            lifecycle: watch::Sender::new(start.lifecycle),
            network: watch::Sender::new(Network {
                kind: start.network,
                change: 0,
            }),
            can_authenticate: watch::Sender::new(start.can_authenticate),
        }
    }

    /// Builds the real object over a fake port, for the tests of a higher crate.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn with_port(port: Arc<dyn BiometricPrompt>, start: StartValues) -> Self {
        Self::build(port, start)
    }

    /// Asks for a prompt. While one is open this opens no second one: it returns the open
    /// prompt's outcome, or [`PromptOutcome::Busy`] at once when the open prompt accepts the
    /// screen lock and `fallback` does not. So a success always means what the caller asked for.
    pub async fn request_prompt(&self, fallback: CredentialFallback) -> PromptOutcome {
        self.gate.request(fallback).await
    }

    /// Asks for a prompt of the caller's own: while any other is open it answers
    /// [`PromptOutcome::Busy`] at once and opens nothing. So a success is a proof given for this
    /// request, and not one somebody gave for another.
    pub async fn request_new_prompt(&self, fallback: CredentialFallback) -> PromptOutcome {
        self.gate.request_new(fallback).await
    }

    /// The shell reports a lifecycle change with the elapsed realtime it read.
    pub fn set_lifecycle(&self, state: AppState, elapsed: ElapsedRealtime) {
        self.lifecycle.send_replace(Lifecycle { state, elapsed });
    }

    /// The shell reports a network change. Every call is a new value, also when the kind
    /// repeats.
    pub fn set_network(&self, kind: NetworkKind) {
        self.network
            .send_modify(|network| *network = network.next(kind));
    }

    /// The shell reports what the device can authenticate with; it does so again on every
    /// resume.
    pub fn set_can_authenticate(&self, value: CanAuthenticate) {
        self.can_authenticate.send_replace(value);
    }

    /// The app lifecycle.
    #[must_use]
    pub fn lifecycle(&self) -> Watch<Lifecycle> {
        Watch::new(self.lifecycle.subscribe())
    }

    /// The network.
    #[must_use]
    pub fn network(&self) -> Watch<Network> {
        Watch::new(self.network.subscribe())
    }

    /// What the device can authenticate with.
    #[must_use]
    pub fn can_authenticate(&self) -> Watch<CanAuthenticate> {
        Watch::new(self.can_authenticate.subscribe())
    }

    /// How many requests joined the open prompt after the one that opened it; 0 again when
    /// the next prompt opens. Lets a test know a request joined without a sleep.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn prompt_joiners(&self) -> Watch<usize> {
        Watch::new(self.gate.shared.joiners.subscribe())
    }

    /// Holds the end of the next prompt halfway: its slot is free and "not showing" is not told.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn hold_closing(&self) -> HeldClosing {
        self.gate.shared.closing.hold()
    }

    /// Whether a prompt is showing.
    #[must_use]
    pub fn prompt_showing(&self) -> Watch<PromptShowing> {
        Watch::new(self.gate.shared.showing.subscribe())
    }
}
