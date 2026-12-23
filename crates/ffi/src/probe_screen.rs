//! The probe of the screen-object pattern (#587): one object per screen, built from the inputs
//! of its destination, with a state stream and commands. No feature crate has a screen object
//! yet, so this one shows the Rust half and lets an instrumented test check that closing the
//! Kotlin object drops the Rust one. Only the `test-probes` build has it.
//!
//! A screen object has no `UniFFI` constructor: Kotlin gets it from a method of `Core` or of
//! another object (`constructor_guard.rs`). It answers its current state at once and tells the
//! changes through the bridge of `stream.rs`, so the first composition has a state to draw.
//!
//! The live count is of the state behind an object, which the object and each of its
//! subscriptions hold. It reaches zero only when the object was closed and every subscription
//! was cancelled, so a leak of either keeps it above zero.

use std::sync::Arc;

use gatuno_core::ErrorCode;
use tokio::sync::watch;

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// What the probe screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct ProbeScreenState {
    /// The input the screen was built from.
    pub start: i32,
    /// The input plus every amount added since.
    pub total: i32,
}

/// The state behind one screen. Dropping the last reference to it uncounts the screen.
#[derive(Debug)]
struct Shared {
    state: watch::Sender<ProbeScreenState>,
    /// How many screens of the `Core` are alive.
    live: watch::Sender<u32>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        self.live.send_modify(|live| *live = live.saturating_sub(1));
    }
}

/// The screen object of the probe. Kotlin gets it from `Core::probe_screen` and closes it when
/// the screen leaves the back stack.
#[derive(Debug, uniffi::Object)]
pub struct ProbeScreen {
    shared: Arc<Shared>,
    gate: Gate,
}

impl ProbeScreen {
    /// Builds a screen from its input and counts it in `live`, the count `Core` holds.
    pub(crate) fn open(gate: Gate, live: &watch::Sender<u32>, start: i32) -> Arc<Self> {
        live.send_modify(|live| *live = live.saturating_add(1));
        let first = ProbeScreenState {
            start,
            total: start,
        };
        let shared = Shared {
            state: watch::Sender::new(first),
            live: live.clone(),
        };
        Arc::new(Self {
            shared: Arc::new(shared),
            gate,
        })
    }

    /// Waits until no screen counted in `live` is alive.
    pub(crate) async fn none_left(live: watch::Sender<u32>) {
        let mut count = live.subscribe();
        // `live` is a sender, so the wait cannot end before the count is zero.
        count.wait_for(|count| *count == 0).await.map(drop).ok();
    }
}

#[uniffi::export]
impl ProbeScreen {
    /// The state now, so the screen has one before the first value of the stream arrives.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn state(&self) -> Result<ProbeScreenState, ErrorCode> {
        self.gate.enter()?;
        Ok(*self.shared.state.borrow())
    }

    /// Tells `listener` the state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_state(
        &self,
        listener: Arc<dyn ProbeScreenStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = Watching {
            state: self.shared.state.subscribe(),
            _shared: Arc::clone(&self.shared),
        };
        self.gate.subscribe(watched, StateSink(listener))
    }

    /// The command of the probe: adds `amount` to the total.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn add(&self, amount: i32) -> Result<(), ErrorCode> {
        self.gate.enter()?;
        self.shared
            .state
            .send_modify(|state| state.total = state.total.saturating_add(amount));
        Ok(())
    }
}

/// Who is told the state. A call returns at once and never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait ProbeScreenStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: ProbeScreenState) -> Result<(), ListenerFailure>;
    /// The screen is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct StateSink(Arc<dyn ProbeScreenStateListener>);

impl Listener for StateSink {
    type Value = ProbeScreenState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

/// The state as one subscription watches it. It keeps the state behind the screen alive, so a
/// subscription that is never cancelled shows in the live count.
struct Watching {
    state: watch::Receiver<ProbeScreenState>,
    _shared: Arc<Shared>,
}

impl Watched for Watching {
    type Value = ProbeScreenState;

    fn current(&self) -> ProbeScreenState {
        *self.state.borrow()
    }

    async fn changed(&mut self) -> Option<ProbeScreenState> {
        self.state.changed().await.ok()?;
        Some(*self.state.borrow_and_update())
    }
}

#[cfg(test)]
#[path = "probe_screen_tests.rs"]
mod tests;
