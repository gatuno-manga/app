//! The scope of the session, read from `gatuno-session`.

use std::sync::Arc;

use gatuno_session::Session;

use crate::domain::{Scope, ScopeSource};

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

impl ScopeSource for SessionScopes {
    fn current(&self) -> Scope {
        Scope::new(&self.session.scope())
    }
}
