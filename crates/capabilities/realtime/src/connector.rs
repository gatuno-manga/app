//! The one function every connect goes through: over the network, or over a scripted function
//! in tests (`test-support`). The rules of the client run before and after it.
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

#[cfg(feature = "test-support")]
use std::sync::{Arc, Mutex, PoisonError};

#[cfg(feature = "test-support")]
use crate::link::ConnectFuture;
use crate::link::{ConnectReply, ConnectRequest};
use crate::network;
use crate::tls::Trust;

#[cfg(feature = "test-support")]
type Script = Box<dyn Fn(ConnectRequest) -> ConnectFuture + Send + Sync>;

/// A scripted connect function and the requests it got.
#[cfg(feature = "test-support")]
pub(super) struct Scripted {
    script: Script,
    record: Mutex<Vec<ConnectRequest>>,
}

#[cfg(feature = "test-support")]
impl std::fmt::Debug for Scripted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Scripted")
    }
}

#[cfg(feature = "test-support")]
impl Scripted {
    pub(super) fn new(
        script: impl Fn(ConnectRequest) -> ConnectFuture + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            script: Box::new(script),
            record: Mutex::new(Vec::new()),
        })
    }

    pub(super) fn recorded(&self) -> Vec<ConnectRequest> {
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    async fn connect(&self, request: ConnectRequest) -> ConnectReply {
        self.record
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(request.clone());
        (self.script)(request).await
    }
}

#[derive(Debug)]
pub(super) enum Connector {
    Network(Trust),
    #[cfg(feature = "test-support")]
    Scripted(Arc<Scripted>),
}

impl Connector {
    pub(super) async fn connect(&self, request: ConnectRequest) -> ConnectReply {
        match self {
            // Boxed: the connect of rumqttc is a large future, and it would be part of every
            // future that calls `Realtime::connect`.
            Self::Network(trust) => Box::pin(network::connect(trust, request)).await,
            #[cfg(feature = "test-support")]
            Self::Scripted(scripted) => scripted.connect(request).await,
        }
    }
}
