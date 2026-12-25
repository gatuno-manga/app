//! Who is signed in, over the session.

use std::sync::Arc;

use gatuno_core::{RequestScope, UserId};
use gatuno_session::{AuthState, Session, Watch};

use crate::domain::{Accounts, PortFuture, UserChanges};

/// The port over [`Session`].
#[derive(Debug, Clone)]
pub struct SessionAccounts {
    session: Arc<Session>,
}

impl SessionAccounts {
    /// The port over `session`.
    #[must_use]
    pub const fn new(session: Arc<Session>) -> Self {
        Self { session }
    }
}

impl Accounts for SessionAccounts {
    fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    fn user(&self) -> Option<UserId> {
        self.session.auth_state().current().user_id().cloned()
    }

    fn watch(&self) -> Box<dyn UserChanges> {
        Box::new(AuthChanges(self.session.auth_state()))
    }
}

#[derive(Debug)]
struct AuthChanges(Watch<AuthState>);

impl UserChanges for AuthChanges {
    fn next(&mut self) -> PortFuture<'_, Option<UserId>> {
        Box::pin(next_user(&mut self.0))
    }
}

async fn next_user(auth: &mut Watch<AuthState>) -> Option<UserId> {
    match auth.changed().await {
        Some(state) => state.user_id().cloned(),
        None => std::future::pending().await,
    }
}
