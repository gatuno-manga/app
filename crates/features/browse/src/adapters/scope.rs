//! The scope port over `session`.

use std::sync::Arc;

use gatuno_core::RequestScope;
use gatuno_session::{AuthState, Session, Watch};

use crate::domain::{PortFuture, Scope, Watcher, Watching};

/// The scope of a [`Session`].
#[derive(Debug, Clone)]
pub struct SessionScope {
    session: Arc<Session>,
}

impl SessionScope {
    /// The port over `session`.
    #[must_use]
    pub const fn new(session: Arc<Session>) -> Self {
        Self { session }
    }
}

impl Scope for SessionScope {
    fn current(&self) -> RequestScope {
        self.session.scope()
    }

    fn watch(&self) -> Watcher<RequestScope> {
        Box::new(ScopeWatch {
            session: Arc::clone(&self.session),
            auth: self.session.auth_state(),
        })
    }
}

/// Tells the scope each time the auth state changes: a sign-in, a sign-out or another user.
#[derive(Debug)]
struct ScopeWatch {
    session: Arc<Session>,
    auth: Watch<AuthState>,
}

impl ScopeWatch {
    async fn next(&mut self) -> Option<RequestScope> {
        self.auth.changed().await?;
        Some(self.session.scope())
    }
}

impl Watching<RequestScope> for ScopeWatch {
    fn changed(&mut self) -> PortFuture<'_, Option<RequestScope>> {
        Box::pin(self.next())
    }
}
