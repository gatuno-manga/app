//! The scope an operation captures when it starts.

use gatuno_core::{Generation, RequestScope};

use crate::domain::user::UserKey;

/// The (generation, user) an operation started in. A guest has the guest key.
///
/// Every write of the crate takes one and stores rows of its user only; a write whose scope is
/// older than the session's stores nothing. No function of the crate reads the auth state at
/// write time to find "the current user". A scope read after a sign-out and a new sign-in has
/// another generation, so it is a different scope from the first.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Scope {
    generation: Generation,
    user: UserKey,
}

impl Scope {
    /// The scope of a request scope the session handed out.
    #[must_use]
    pub fn new(request: &RequestScope) -> Self {
        Self {
            generation: request.generation(),
            user: UserKey::of(request.user_id()),
        }
    }

    /// The generation the operation started in.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// The user the rows belong to.
    #[must_use]
    pub const fn user(&self) -> &UserKey {
        &self.user
    }

    /// Whether a write captured under `self` may still be applied under `current`.
    #[must_use]
    pub fn is_current(&self, current: &Self) -> bool {
        self == current
    }
}

/// Where the scope of the session is read: when an operation starts, and under the store lock
/// when a write is checked.
pub trait ScopeSource: Send + Sync + std::fmt::Debug {
    /// The scope of the session now.
    fn current(&self) -> Scope;
}
