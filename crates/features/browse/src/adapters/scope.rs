//! The scope port over `session`.

use std::sync::Arc;

use gatuno_core::{RequestScope, UserId};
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

    fn watch(&self) -> Watcher<Option<UserId>> {
        let auth = self.session.auth_state();
        Box::new(UserWatch {
            last: user_of(&auth.current()),
            auth,
        })
    }
}

fn user_of(state: &AuthState) -> Option<UserId> {
    state.user_id().cloned()
}

/// Tells the user each time it changes. The auth state also changes when a refresh brings other
/// roles for the same user, which is no reason to load the list again.
#[derive(Debug)]
struct UserWatch {
    auth: Watch<AuthState>,
    last: Option<UserId>,
}

/// A free function because of the nesting lint: a method of an `impl` already is one level.
async fn next_user(watch: &mut UserWatch) -> Option<Option<UserId>> {
    let mut user = watch.last.clone();
    while user == watch.last {
        user = user_of(&watch.auth.changed().await?);
    }
    watch.last.clone_from(&user);
    Some(user)
}

impl Watching<Option<UserId>> for UserWatch {
    fn changed(&mut self) -> PortFuture<'_, Option<Option<UserId>>> {
        Box::pin(next_user(self))
    }
}
