//! The test constructor and the scripted transport (#591). Compiled only with the
//! `test-support` feature. A scripted transport opens no socket and skips TLS and the verifier;
//! the origin rule, the generation rule and the error mapping still run around it.

use crate::client::{Config, Http};
use crate::transport::{ReplyFuture, SentRequest};
use crate::transport::{Scripted, Transport};

impl Http {
    /// Builds a client whose requests go through `script`, with a base URL or in the "no
    /// server" state. The function gets each request and answers with a response, a typed
    /// failure, or a future that stays pending until the test releases it.
    pub fn with_transport(
        config: Config,
        script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
    ) -> Self {
        Self::over(config, Transport::Scripted(Scripted::new(script)))
    }

    /// The requests the scripted transport got, in order. Empty over reqwest.
    #[must_use]
    pub fn recorded(&self) -> Vec<SentRequest> {
        match self.transport() {
            Transport::Scripted(scripted) => scripted.recorded(),
            Transport::Network(_) => Vec::new(),
        }
    }
}
