//! `UniFFI` bindings of the `global_state` module of the app crate (#571): the global state
//! record, the offline value, the pop fallback and the watchable state.
//!
//! The commands are exports of the `app` object and read the crate's values; this file holds no
//! logic. The fatal error is raised in Rust only (`GlobalStates::raise_fatal`), so no command
//! raises it. No variant or field is named like a Kotlin standard type (`List`, `Map`, `Set`,
//! `Result`, `Error`): the generated code would shadow it.

use std::sync::Arc;

use gatuno_app::destinations::Destination;
use gatuno_app::global_state::{self, Connection, GlobalState};
use gatuno_core::ErrorCode;

use crate::app::App;
use crate::stream::{Listener, ListenerFailure, Subscription};

/// Whether the banner of "the server does not answer" shows.
#[uniffi::remote(Enum)]
pub enum Connection {
    /// The server answers, or nothing has disproved it, or no server is set.
    Online,
    /// A server is set and it does not answer.
    Offline,
}

/// What the shell reads besides the navigation state.
#[uniffi::remote(Record)]
pub struct GlobalState {
    /// The offline state.
    pub connection: Connection,
    /// The fatal error code, or none. Once set it stays.
    pub fatal: Option<ErrorCode>,
    /// The detail the settings list-detail layout shows first.
    pub settings_detail: Destination,
}

#[uniffi::export]
impl App {
    /// The destination the host shows when back has nothing to pop: home.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn pop_fallback(&self) -> Result<Destination, ErrorCode> {
        let gate = self.gate();
        gate.enter()?;
        Ok(global_state::pop_fallback())
    }

    /// Tells `listener` the global state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_global_state(
        &self,
        listener: Arc<dyn GlobalStateListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.global_states().state();
        let gate = self.gate();
        gate.subscribe(watched, GlobalStateSink(listener))
    }
}

/// Who is told the global state. A call returns at once and never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait GlobalStateListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: GlobalState) -> Result<(), ListenerFailure>;
    /// The states are gone: none follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct GlobalStateSink(Arc<dyn GlobalStateListener>);

impl Listener for GlobalStateSink {
    type Value = GlobalState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}
