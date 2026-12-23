//! The profile of a user, as the profile endpoint gives it (`USER-C15`), and the display-name
//! rule (`USER-C2`).

use gatuno_core::UserId;

/// A date and time as the server wrote it (ISO 8601). Nothing in the app compares or formats
/// it yet, so it stays the text that came.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Timestamp(String);

impl Timestamp {
    /// Wraps the text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text, as the server wrote it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether the account is banned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BanState {
    /// The account is banned or suspended.
    Banned,
    /// The account is in good standing.
    NotBanned,
}

/// The ban status of an account. No screen shows it in v1.0.0 (`USER-G4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BanStatus {
    /// Whether the account is banned.
    pub state: BanState,
    /// When a suspension ends, if it has an end.
    pub suspended_until: Option<Timestamp>,
    /// The reason the server gives, if any.
    pub reason: Option<String>,
}

/// Everything the profile endpoint says about a user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The user.
    pub user_id: UserId,
    /// The email address; empty when the server sent none.
    pub email: String,
    /// The name the user chose to show.
    pub name: Option<String>,
    /// The username.
    pub username: Option<String>,
    /// The absolute URL of the avatar.
    pub avatar_url: Option<String>,
    /// The absolute URL of the banner.
    pub banner_url: Option<String>,
    /// The roles, as the server names them.
    pub roles: Vec<String>,
    /// The highest sensitive-content weight the user may see.
    pub max_sensitive_content_weight: i64,
    /// The ban status, when the server sent one.
    pub ban: Option<BanStatus>,
    /// When the account was created.
    pub created_at: Option<Timestamp>,
    /// When the account last changed.
    pub updated_at: Option<Timestamp>,
}

impl Profile {
    /// The name to show for the user: the profile name, else the username, else the part of
    /// the email before the `@` (`USER-C2`). A blank name or username counts as none.
    #[must_use]
    pub fn display_name(&self) -> &str {
        [self.name.as_deref(), self.username.as_deref()]
            .into_iter()
            .flatten()
            .find(|text| !text.trim().is_empty())
            .unwrap_or_else(|| local_part(&self.email))
    }
}

/// The part of an email address before the first `@`.
fn local_part(email: &str) -> &str {
    email.split('@').next().unwrap_or(email)
}

#[cfg(test)]
mod tests {
    use gatuno_core::UserId;

    use crate::domain::profile::Profile;

    fn profile(name: Option<&str>, username: Option<&str>) -> Profile {
        Profile {
            user_id: UserId::new("123e4567-e89b-12d3-a456-426614174000").unwrap(),
            email: "ana.lima@example.com".to_owned(),
            name: name.map(str::to_owned),
            username: username.map(str::to_owned),
            avatar_url: None,
            banner_url: None,
            roles: Vec::new(),
            max_sensitive_content_weight: 0,
            ban: None,
            created_at: None,
            updated_at: None,
        }
    }

    #[test]
    fn the_profile_name_comes_first() {
        assert_eq!(profile(Some("Ana"), Some("ana")).display_name(), "Ana");
    }

    #[test]
    fn the_username_stands_in_for_a_missing_name() {
        assert_eq!(profile(None, Some("ana")).display_name(), "ana");
    }

    #[test]
    fn the_local_part_of_the_email_stands_in_for_both() {
        assert_eq!(profile(None, None).display_name(), "ana.lima");
    }

    #[test]
    fn a_blank_name_or_username_counts_as_none() {
        assert_eq!(profile(Some("  "), Some("ana")).display_name(), "ana");
        assert_eq!(profile(Some(""), Some(" ")).display_name(), "ana.lima");
    }
}
