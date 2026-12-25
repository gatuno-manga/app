//! Who is signed in, over `session`.

use std::sync::Arc;

use gatuno_core::UserId;
use gatuno_session::{AuthState, Session, Watch};

use crate::domain::{PortFuture, Users, Watcher, Watching};

/// The port over the auth state of [`Session`]. It never reads `Session::scope`, whose lock can
/// be held during a write to the secret store.
#[derive(Debug, Clone)]
pub struct SessionUsers {
    session: Arc<Session>,
}

impl SessionUsers {
    /// The port over `session`.
    #[must_use]
    pub const fn new(session: Arc<Session>) -> Self {
        Self { session }
    }
}

fn user_of(state: &AuthState) -> Option<UserId> {
    state.user_id().cloned()
}

impl Users for SessionUsers {
    fn current(&self) -> Option<UserId> {
        user_of(&self.session.auth_state().current())
    }

    fn watch(&self) -> Watcher<Option<UserId>> {
        Box::new(AuthWatch {
            inner: self.session.auth_state(),
        })
    }
}

#[derive(Debug)]
struct AuthWatch {
    inner: Watch<AuthState>,
}

impl AuthWatch {
    async fn next(&mut self) -> Option<Option<UserId>> {
        self.inner.changed().await.map(|state| user_of(&state))
    }
}

impl Watching<Option<UserId>> for AuthWatch {
    fn current(&self) -> Option<UserId> {
        user_of(&self.inner.current())
    }

    fn changed(&mut self) -> PortFuture<'_, Option<Option<UserId>>> {
        Box::pin(self.next())
    }
}
