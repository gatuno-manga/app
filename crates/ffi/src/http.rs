//! `UniFFI` bindings of the `gatuno-http` crate.
//!
//! No command yet. Records, objects and error mapping go here and in no other file.

use std::sync::Arc;

use crate::gate::Gate;
use crate::init_error::InitError;

/// The `http` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Http {
    #[cfg_attr(
        not(any(test, feature = "test-probes")),
        expect(dead_code, reason = "only the probe and the tests send a request")
    )]
    inner: Arc<gatuno_http::Http>,
    _gate: Gate,
}

impl Http {
    /// Builds the client. Without a server it starts in the "no server" state. It runs inside
    /// the runtime of `Core`.
    pub(crate) fn open(gate: Gate, config: gatuno_http::Config) -> Result<Self, InitError> {
        let inner = gatuno_http::Http::build(config).map_err(|_| InitError::NetworkUnavailable)?;
        Ok(Self {
            inner: Arc::new(inner),
            _gate: gate,
        })
    }

    /// The crate's object.
    #[cfg_attr(
        not(any(test, feature = "test-probes")),
        expect(dead_code, reason = "only the probe and the tests send a request")
    )]
    pub(crate) fn inner(&self) -> Arc<gatuno_http::Http> {
        Arc::clone(&self.inner)
    }
}
