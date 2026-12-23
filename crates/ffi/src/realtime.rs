//! `UniFFI` bindings of the `gatuno-realtime` crate.
//!
//! No command yet. Records, objects and error mapping go here and in no other file.

use crate::gate::Gate;
use crate::init_error::InitError;

/// The `realtime` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Realtime {
    _inner: gatuno_realtime::Realtime,
    _gate: Gate,
}

impl Realtime {
    /// Builds the client. It opens no connection: `progress` asks for one.
    pub(crate) fn open(gate: Gate, config: gatuno_realtime::Config) -> Result<Self, InitError> {
        let inner =
            gatuno_realtime::Realtime::build(config).map_err(|_| InitError::NetworkUnavailable)?;
        Ok(Self {
            _inner: inner,
            _gate: gate,
        })
    }
}
