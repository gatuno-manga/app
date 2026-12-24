//! What the transfer reads of the session and of the client: the scope, and whether the server
//! answers.

use std::sync::Arc;

use gatuno_core::RequestScope;
use gatuno_http::{Http, Reachability, Watch};
use gatuno_session::Session;

use crate::domain::{Link, PortFuture, Reach, ReachWatch, Scopes};

/// The (generation, user) the session holds now.
#[derive(Debug, Clone)]
pub struct SessionScopes {
    session: Arc<Session>,
}

impl SessionScopes {
    /// The source over the session.
    #[must_use]
    pub const fn new(session: Arc<Session>) -> Self {
        Self { session }
    }
}

impl Scopes for SessionScopes {
    fn current(&self) -> RequestScope {
        self.session.scope()
    }
}

const fn link_of(reachability: Reachability) -> Link {
    match reachability {
        Reachability::Reachable => Link::Reachable,
        Reachability::Unreachable => Link::Unreachable,
    }
}

/// Whether the server answers, from the reachability of `gatuno-http` (#377).
#[derive(Debug, Clone)]
pub struct HttpReach {
    http: Arc<Http>,
}

impl HttpReach {
    /// The reachability of the client.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }
}

impl Reach for HttpReach {
    fn watch(&self) -> Box<dyn ReachWatch> {
        Box::new(Watching {
            inner: self.http.reachability(),
        })
    }
}

#[derive(Debug)]
struct Watching {
    inner: Watch<Reachability>,
}

impl Watching {
    async fn next(&mut self) -> Option<Link> {
        self.inner.changed().await.map(link_of)
    }
}

impl ReachWatch for Watching {
    fn current(&self) -> Link {
        link_of(self.inner.current())
    }

    fn changed(&mut self) -> PortFuture<'_, Option<Link>> {
        Box::pin(self.next())
    }
}
