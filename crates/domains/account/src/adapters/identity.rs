//! The identity port over the session: its scope and the changes of its auth state.

use std::sync::Arc;

use gatuno_core::RequestScope;
use gatuno_session::{AuthState, Session, Watch};

use crate::domain::{Identity, IdentityChanges, PortFuture};

/// The session, as the account crate sees it.
#[derive(Debug, Clone)]
pub struct SessionIdentity {
    session: Arc<Session>,
}

impl SessionIdentity {
    /// Wraps the session.
    #[must_use]
    pub const fn new(session: Arc<Session>) -> Self {
        Self { session }
    }
}

impl Identity for SessionIdentity {
    fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    fn changes(&self) -> Box<dyn IdentityChanges> {
        Box::new(AuthChanges(self.session.auth_state()))
    }
}

/// The auth state of the session, watched for its changes only: the value is read through
/// [`Identity::scope`], with the generation.
#[derive(Debug)]
struct AuthChanges(Watch<AuthState>);

impl IdentityChanges for AuthChanges {
    fn next(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(next_change(&mut self.0))
    }
}

async fn next_change(auth: &mut Watch<AuthState>) -> Option<()> {
    auth.changed().await.map(drop)
}
