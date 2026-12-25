//! Who is signed in, over `session`.

use std::sync::Arc;

use gatuno_progress::UserKey;
use gatuno_session::{AuthState, Session, Watch};

use crate::domain::{Accounts, PortFuture, Watcher, Watching};

/// The port over the auth state of [`Session`].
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

fn user_of(state: &AuthState) -> UserKey {
    UserKey::of(state.user_id())
}

impl Accounts for SessionAccounts {
    fn current(&self) -> UserKey {
        user_of(&self.session.auth_state().current())
    }

    fn watch(&self) -> Watcher<UserKey> {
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
    async fn next(&mut self) -> Option<UserKey> {
        self.inner.changed().await.map(|state| user_of(&state))
    }
}

impl Watching<UserKey> for AuthWatch {
    fn current(&self) -> UserKey {
        user_of(&self.inner.current())
    }

    fn changed(&mut self) -> PortFuture<'_, Option<UserKey>> {
        Box::pin(self.next())
    }
}
