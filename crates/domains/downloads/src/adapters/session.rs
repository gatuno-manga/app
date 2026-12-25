//! What the transfer reads of the session and of the client: the scope, and whether the server
//! answers.

use std::sync::Arc;

use gatuno_core::{RequestScope, ServerPresence};
use gatuno_http::{Http, Reachability, Watch};
use gatuno_session::{AuthState, Session};

use crate::domain::{Link, PortFuture, Reach, ReachWatch, ScopeWatch, Scopes};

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

    fn watch(&self) -> Box<dyn ScopeWatch> {
        Box::new(Authenticating {
            inner: self.session.auth_state(),
        })
    }
}

/// The scope changes with the authentication state: a sign-in, a sign-out, another account.
#[derive(Debug)]
struct Authenticating {
    inner: gatuno_session::Watch<AuthState>,
}

impl Authenticating {
    async fn next(&mut self) {
        match self.inner.changed().await {
            Some(_) => (),
            // A session that is gone changes nothing more.
            None => std::future::pending().await,
        }
    }
}

impl ScopeWatch for Authenticating {
    fn changed(&mut self) -> PortFuture<'_, ()> {
        Box::pin(self.next())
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

async fn confirmed(http: &Http) -> Link {
    if http.confirm_away().await {
        Link::Unreachable
    } else {
        Link::Reachable
    }
}

impl Reach for HttpReach {
    fn watch(&self) -> Box<dyn ReachWatch> {
        Box::new(Watching {
            inner: self.http.reachability(),
        })
    }

    fn settled(&self) -> PortFuture<'_, Link> {
        Box::pin(confirmed(&self.http))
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
