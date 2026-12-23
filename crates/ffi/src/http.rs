//! `UniFFI` bindings of the `gatuno-http` crate: the reachability of the server, which Kotlin
//! watches.
//!
//! Records, objects and error mapping go here and in no other file.

use std::sync::Arc;

use gatuno_core::ErrorCode;
use gatuno_http::Reachability;

use crate::gate::Gate;
use crate::init_error::InitError;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `http` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Http {
    inner: Arc<gatuno_http::Http>,
    gate: Gate,
}

impl Http {
    /// Builds the client. Without a server it starts in the "no server" state. It runs inside
    /// the runtime of `Core`.
    pub(crate) fn open(gate: Gate, config: gatuno_http::Config) -> Result<Self, InitError> {
        let inner = gatuno_http::Http::build(config).map_err(|_| InitError::NetworkUnavailable)?;
        Ok(Self {
            inner: Arc::new(inner),
            gate,
        })
    }

    /// The crate's object.
    pub(crate) fn inner(&self) -> Arc<gatuno_http::Http> {
        Arc::clone(&self.inner)
    }
}

#[uniffi::export]
impl Http {
    /// Tells `listener` whether the server answers now and then each change, until the
    /// subscription is cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_reachability(
        &self,
        listener: Arc<dyn ReachabilityListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.inner.reachability();
        self.gate.subscribe(watched, ReachabilitySink(listener))
    }
}

/// Whether the server answers. Declared again here so `UniFFI` implements its traits for the
/// crate's type itself; the compiler checks that the list matches.
#[uniffi::remote(Enum)]
pub enum Reachability {
    Reachable,
    Unreachable,
}

/// Who is told the reachability. A call returns at once and never calls the accessor of `Core`.
#[uniffi::export(with_foreign)]
pub trait ReachabilityListener: Send + Sync + std::fmt::Debug {
    /// The reachability: the current one first, then each change.
    fn value(&self, reachability: Reachability) -> Result<(), ListenerFailure>;
    /// The client is gone: no value follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct ReachabilitySink(Arc<dyn ReachabilityListener>);

impl Listener for ReachabilitySink {
    type Value = Reachability;

    fn value(&self, value: Reachability) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

impl<T: Clone + Send + Sync + 'static> Watched for gatuno_http::Watch<T> {
    type Value = T;

    fn current(&self) -> T {
        Self::current(self)
    }

    async fn changed(&mut self) -> Option<T> {
        Self::changed(self).await
    }
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod tests;
