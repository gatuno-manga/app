//! The watched value of the crate (`USER-C6`) and the summary of it that crosses to Kotlin.

use gatuno_core::UserId;

use crate::domain::profile::Profile;

/// A signed-in user and what is known of their profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedIn {
    /// The user the session names.
    pub user_id: UserId,
    /// The last profile of that user: cached, fetched or returned by an upload. `None` until
    /// one is known, as right after a first sign-in.
    pub profile: Option<Box<Profile>>,
}

/// Who uses the app: the guest, or a signed-in user with their profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileState {
    /// Nobody is signed in: the guest user.
    Guest,
    /// A user is signed in.
    SignedIn(SignedIn),
}

impl ProfileState {
    /// The state for the user of a session, or the guest when it has none.
    #[must_use]
    pub fn of(user_id: Option<UserId>, profile: Option<Profile>) -> Self {
        let profile = profile.map(Box::new);
        user_id.map_or(Self::Guest, |user_id| signed_in(user_id, profile))
    }

    /// The profile, when a user is signed in and one is known.
    #[must_use]
    pub fn profile(&self) -> Option<&Profile> {
        match self {
            Self::Guest => None,
            Self::SignedIn(signed_in) => signed_in.profile.as_deref(),
        }
    }

    /// What a top bar shows of this state.
    #[must_use]
    pub fn summary(&self) -> ProfileSummary {
        match self {
            Self::Guest => ProfileSummary::Guest,
            Self::SignedIn(signed_in) => summary_of(signed_in.profile.as_deref()),
        }
    }
}

const fn signed_in(user_id: UserId, profile: Option<Box<Profile>>) -> ProfileState {
    ProfileState::SignedIn(SignedIn { user_id, profile })
}

fn summary_of(profile: Option<&Profile>) -> ProfileSummary {
    ProfileSummary::SignedIn {
        display_name: profile.map(|known| known.display_name().to_owned()),
        avatar_url: profile.and_then(|known| known.avatar_url.clone()),
    }
}

/// What the profile action of a top bar shows: the guest, or the name and the avatar of the
/// signed-in user. It holds no email, role, ban status or date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileSummary {
    /// Nobody is signed in.
    Guest,
    /// A user is signed in.
    SignedIn {
        /// The display name of `USER-C2`; `None` until a profile of the user is known.
        display_name: Option<String>,
        /// The absolute URL of the avatar, when the user has one.
        avatar_url: Option<String>,
    },
}
