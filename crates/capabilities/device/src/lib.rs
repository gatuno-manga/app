//! The device capability crate: the biometric prompt port, the prompt gate and four watchable
//! values (#544).
//!
//! The shell supplies three of them (lifecycle, network, "device can authenticate") through
//! the `set_*` entries; the gate sets the fourth ("prompt showing"). The crate holds no
//! feature rule: when to prompt and what a lifecycle change means belong to higher crates.

mod prompt;
mod values;

use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::watch;

/// Re-exported so an implementation of the port (a fake in a test) needs no dependency of its own.
pub use async_trait::async_trait;
pub use prompt::{BiometricPrompt, PromptOutcome};
pub use values::{
    AppState, CanAuthenticate, CredentialFallback, ElapsedRealtime, Lifecycle, Network,
    NetworkKind, PromptShowing, StartValues, Watch,
};

type Open = watch::Receiver<Option<PromptOutcome>>;

/// What the gate and the task it spawns share.
#[derive(Debug)]
struct Shared {
    port: Arc<dyn BiometricPrompt>,
    open: Mutex<Option<Open>>,
    showing: watch::Sender<PromptShowing>,
    /// Requests that joined the open prompt; a test waits on it instead of sleeping.
    #[cfg(feature = "test-support")]
    joiners: watch::Sender<usize>,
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
    shared
        .open
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take();
    shared.showing.send_replace(PromptShowing::NotShowing);
    sender.send_replace(Some(outcome));
}

/// The outcome of the prompt behind `open`; a prompt that vanished without one failed.
async fn outcome_of(mut open: Open) -> PromptOutcome {
    let waited = open.wait_for(Option::is_some).await;
    waited.map_or(PromptOutcome::Failed, |done| {
        done.unwrap_or(PromptOutcome::Failed)
    })
}

impl Shared {
    fn open_new(self: &Arc<Self>, slot: &mut Option<Open>, fallback: CredentialFallback) -> Open {
        let (sender, receiver) = watch::channel(None);
        *slot = Some(receiver.clone());
        self.showing.send_replace(PromptShowing::Showing);
        #[cfg(feature = "test-support")]
        self.joiners.send_replace(0);
        tokio::spawn(run_prompt(Arc::clone(self), fallback, sender));
        receiver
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

    fn join_or_open(self: &Arc<Self>, fallback: CredentialFallback) -> Open {
        let mut slot = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        slot.clone()
            .inspect(|_| self.note_joiner())
            .unwrap_or_else(|| self.open_new(&mut slot, fallback))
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
            }),
        }
    }

    /// Joins the open prompt, or opens one. The port call runs on its own task, so it
    /// finishes whatever happens to the callers waiting on it.
    async fn request(&self, fallback: CredentialFallback) -> PromptOutcome {
        outcome_of(self.shared.join_or_open(fallback)).await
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

    /// Asks for a prompt. While one is open this opens no second one and returns the open
    /// prompt's outcome, whatever `fallback` says.
    pub async fn request_prompt(&self, fallback: CredentialFallback) -> PromptOutcome {
        self.gate.request(fallback).await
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

    /// Whether a prompt is showing.
    #[must_use]
    pub fn prompt_showing(&self) -> Watch<PromptShowing> {
        Watch::new(self.gate.shared.showing.subscribe())
    }
}
