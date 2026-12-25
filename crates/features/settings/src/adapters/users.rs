//! Who is signed in, over `session`.

use std::sync::Arc;

use gatuno_core::UserId;
use gatuno_session::{AuthState, Session, Watch};

use crate::domain::{Changes, PortFuture, Users};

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

impl Users for SessionUsers {
    fn current(&self) -> Option<UserId> {
        self.session.auth_state().current().user_id().cloned()
    }

    fn changes(&self) -> Box<dyn Changes> {
        Box::new(AuthChanges(self.session.auth_state()))
    }
}

#[derive(Debug)]
struct AuthChanges(Watch<AuthState>);

impl Changes for AuthChanges {
    fn next(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(moved(&mut self.0))
    }
}

async fn moved(watch: &mut Watch<AuthState>) -> Option<()> {
    watch.changed().await.map(drop)
}
