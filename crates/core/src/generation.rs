//! The session generation and the scope a request captures.

use crate::identifier::UserId;

/// Counter bumped whenever the session ends, so a late result of an older session is dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Generation(u64);

impl Generation {
    /// Wraps a generation value.
    #[must_use]
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    /// The counter value.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0
    }

    /// The generation after this one, or `None` when the counter is exhausted.
    #[must_use]
    pub const fn next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}

/// The (generation, user id) pair a request captures when it starts. A guest has no user id.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestScope {
    generation: Generation,
    user_id: Option<UserId>,
}

impl RequestScope {
    /// Captures a generation and the user it was captured for.
    #[must_use]
    pub const fn new(generation: Generation, user_id: Option<UserId>) -> Self {
        Self {
            generation,
            user_id,
        }
    }

    /// The generation the request started in.
    #[must_use]
    pub const fn generation(&self) -> Generation {
        self.generation
    }

    /// The user the request started for, or `None` for a guest.
    #[must_use]
    pub const fn user_id(&self) -> Option<&UserId> {
        self.user_id.as_ref()
    }

    /// Whether a result captured under `self` may still be applied under `current`: both the
    /// generation and the user must be the same.
    #[must_use]
    pub fn is_current(&self, current: &Self) -> bool {
        self == current
    }
}

#[cfg(test)]
mod tests {
    use crate::generation::{Generation, RequestScope};
    use crate::identifier::UserId;

    const SAMPLE: &str = "123e4567-e89b-12d3-a456-426614174000";

    #[test]
    fn next_counts_up_and_stops_at_the_end() {
        assert_eq!(Generation::new(4).next(), Some(Generation::new(5)));
        assert_eq!(Generation::new(u64::MAX).next(), None);
        assert!(Generation::new(1) < Generation::new(2));
        assert_eq!(Generation::new(9).value(), 9);
    }

    #[test]
    fn a_scope_is_current_only_for_the_same_generation_and_user() {
        let user = UserId::new(SAMPLE).unwrap();
        let scope = RequestScope::new(Generation::new(1), Some(user.clone()));
        assert!(scope.is_current(&RequestScope::new(Generation::new(1), Some(user.clone()))));
        assert!(!scope.is_current(&RequestScope::new(Generation::new(2), Some(user))));
        assert!(!scope.is_current(&RequestScope::new(Generation::new(1), None)));
        assert_eq!(scope.generation(), Generation::new(1));
        assert!(scope.user_id().is_some());
    }
}
