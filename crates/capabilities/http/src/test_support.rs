//! The test constructor and the scripted transport (#591). Compiled only with the
//! `test-support` feature. A scripted transport opens no socket and skips TLS and the verifier;
//! the origin rule, the generation rule and the error mapping still run around it.

use http::Method;

use crate::client::{Config, Http};
use crate::reachability::{Monitor, Reachability};
use crate::request::RequestBuilder;
use crate::transport::{ReplyFuture, SentRequest};
use crate::transport::{Scripted, Transport};

impl Http {
    /// Builds a client whose requests go through `script`, with a base URL or in the "no
    /// server" state. The function gets each request and answers with a response, a typed
    /// failure, or a future that stays pending until the test releases it. Like
    /// [`Http::build`] it probes at start and needs a tokio runtime.
    pub fn with_transport(
        config: Config,
        script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
    ) -> Self {
        Self::over(
            config,
            Transport::Scripted(Scripted::new(script)),
            Monitor::new(),
        )
    }

    /// [`Http::with_transport`] with the start reachability the test chose, and no probe at
    /// start. Unreachable probes after the first backoff step.
    pub fn with_reachability(
        config: Config,
        start: Reachability,
        script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
    ) -> Self {
        Self::over(
            config,
            Transport::Scripted(Scripted::new(script)),
            Monitor::at(start),
        )
    }

    /// A `HEAD`, which no crate sends yet: the rules that go by the method cover it.
    #[must_use]
    pub fn head(&self, target: &str) -> RequestBuilder<'_> {
        RequestBuilder::new(self, Method::HEAD, target)
    }

    /// Sets the value, as if the server had just been found so.
    pub fn set_reachability(&self, value: Reachability) {
        self.link().monitor.set(value);
    }

    /// The requests the scripted transport got, in order. Empty over reqwest.
    #[must_use]
    pub fn recorded(&self) -> Vec<SentRequest> {
        match &self.link().transport {
            Transport::Scripted(scripted) => scripted.recorded(),
            Transport::Network(_) => Vec::new(),
        }
    }
}
