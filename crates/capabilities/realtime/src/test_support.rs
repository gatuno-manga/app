//! The test constructor, the scripted connect function and the other end of a scripted
//! connection (#591). Compiled only with the `test-support` feature. A scripted connect opens
//! no socket and skips TLS and the verifier; every rule of the client still runs around it:
//! which host and port, the refusals without an attempt, the credentials, the generation rule
//! and the routing of messages.

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::error::TryRecvError;

use crate::client::{Config, Realtime};
use crate::connector::{Connector, Scripted};
use crate::link::{Command, ConnectFuture, ConnectRequest, Event, Far, Grant, Link};

impl Realtime {
    /// Builds a client whose connects go through `script`. The function gets each request and
    /// answers with a [`Link`], a typed failure, or a future that stays pending until the test
    /// releases it.
    pub fn with_connector(
        config: Config,
        script: impl Fn(ConnectRequest) -> ConnectFuture + Send + Sync + 'static,
    ) -> Self {
        Self::over(config, Connector::Scripted(Scripted::new(script)))
    }

    /// The connects the scripted function got, in order. Empty over the network.
    #[must_use]
    pub fn recorded(&self) -> Vec<ConnectRequest> {
        match self.connector() {
            Connector::Scripted(scripted) => scripted.recorded(),
            Connector::Network(_) => Vec::new(),
        }
    }
}

/// What the client did with a scripted connection, as [`Remote::hung_up`] finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkState {
    /// The client still holds the connection.
    Open,
    /// The client hung up.
    HungUp,
}

/// The broker's end of a scripted connection. Dropping it is a lost connection.
#[derive(Debug)]
pub struct Remote {
    far: Far,
}

impl Link {
    /// A connection for a scripted connect to answer with, and the broker's end of it.
    #[must_use]
    pub fn scripted() -> (Self, Remote) {
        let (link, far) = Self::pair();
        (link, Remote { far })
    }
}

impl Remote {
    /// Sends a message to the client, as the broker would. Nothing happens once the client
    /// has hung up.
    pub fn deliver(&self, topic: &str, payload: &[u8]) {
        let message = Event::Message {
            topic: topic.to_owned(),
            payload: payload.to_vec(),
        };
        // A client that hung up reads nothing; the test asks `hung_up` for that.
        self.far.events.send(message).ok();
    }

    /// Waits for the next subscription the client asks for, grants it and returns its topic.
    /// `None` once the client has hung up.
    pub async fn grant_next(&mut self) -> Option<String> {
        self.answer_next(Grant::Granted).await
    }

    /// Waits for the next subscription the client asks for, refuses it and returns its topic.
    /// `None` once the client has hung up.
    pub async fn refuse_next(&mut self) -> Option<String> {
        self.answer_next(Grant::Refused).await
    }

    async fn answer_next(&mut self, grant: Grant) -> Option<String> {
        let Command::Subscribe { topic, answer } = self.far.commands.recv().await?;
        // The caller may have stopped waiting.
        answer.send(grant).ok();
        Some(topic)
    }

    /// Whether the client has hung up, read without waiting. A subscription that waits for an
    /// answer counts as open.
    #[must_use]
    pub fn state(&mut self) -> LinkState {
        match self.far.commands.try_recv() {
            Err(TryRecvError::Disconnected) => LinkState::HungUp,
            Ok(_) | Err(TryRecvError::Empty) => LinkState::Open,
        }
    }

    /// Waits until the client has hung up, leaving every subscription asked meanwhile
    /// unanswered.
    pub async fn hung_up(&mut self) {
        drain(&mut self.far.commands).await;
    }
}

async fn drain(commands: &mut UnboundedReceiver<Command>) {
    while commands.recv().await.is_some() {}
}
