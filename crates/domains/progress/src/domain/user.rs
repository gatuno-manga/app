//! Whose rows they are.

use gatuno_core::UserId;

/// The key a row is stored under: a user account, or the guest, who has a key of their own.
/// Every call takes the key from its caller; nothing here reads the auth state.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum UserKey {
    /// Not signed in.
    Guest,
    /// A signed-in account.
    User(UserId),
}

impl UserKey {
    /// The key of a request scope's user: `None` is the guest.
    #[must_use]
    pub fn of(user: Option<&UserId>) -> Self {
        user.map_or(Self::Guest, |account| Self::User(account.clone()))
    }

    /// Whether this is the guest.
    #[must_use]
    pub const fn is_guest(&self) -> bool {
        matches!(self, Self::Guest)
    }

    /// The text stored in the `user_key` column. A user id is a hyphenated UUID, so it never
    /// equals the guest's word.
    #[must_use]
    pub fn as_text(&self) -> &str {
        match self {
            Self::Guest => "guest",
            Self::User(account) => account.as_str(),
        }
    }
}
