//! `UniFFI` bindings of the `gatuno-realtime` crate.
//!
//! No command yet. Records, objects and error mapping go here and in no other file.

use std::sync::Arc;

use crate::gate::Gate;
use crate::init_error::InitError;

/// The `realtime` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Realtime {
    inner: Arc<gatuno_realtime::Realtime>,
    _gate: Gate,
}

impl Realtime {
    /// Builds the client. It opens no connection: `progress` asks for one.
    pub(crate) fn open(gate: Gate, config: gatuno_realtime::Config) -> Result<Self, InitError> {
        let inner =
            gatuno_realtime::Realtime::build(config).map_err(|_| InitError::NetworkUnavailable)?;
        Ok(Self {
            inner: Arc::new(inner),
            _gate: gate,
        })
    }

    /// The client, for the sign-out sequence of the app crate.
    pub(crate) fn inner(&self) -> Arc<gatuno_realtime::Realtime> {
        Arc::clone(&self.inner)
    }
}
