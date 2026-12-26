//! The state of the settings hub, and the rule that joins it from what is true now.

use std::fmt;

use gatuno_account::{Profile, ProfileState};
use gatuno_core::UserId;
use gatuno_preferences::{LockState, ReaderValues, SensitiveContent, Theme};

use crate::domain::ports::ScreenLock;

/// What the card shows of a user whose profile is known. Its `Debug` holds no value, for the
/// name can come from the email.
#[derive(Clone, PartialEq, Eq)]
pub struct Known {
    /// The display name, by the rule of `account` (`USER-C2`).
    pub display_name: String,
    /// The email address; empty when the server sent none.
    pub email: String,
    /// The absolute URL of the avatar.
    pub avatar_url: Option<String>,
}

impl fmt::Debug for Known {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Known").finish_non_exhaustive()
    }
}

impl From<&Profile> for Known {
    fn from(profile: &Profile) -> Self {
        Self {
            display_name: profile.display_name().to_owned(),
            email: profile.email.clone(),
            avatar_url: profile.avatar_url.clone(),
        }
    }
}

/// The profile card (`SET-C9`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Card {
    /// Nobody is signed in.
    Guest,
    /// A user is signed in and nothing is known of them yet, as after a first start offline.
    Unnamed,
    /// The last profile known of the user.
    Known(Known),
}

/// An entry of the hub that opens a page. The profile card and the sensitive-content switch are
/// not entries: both are always there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entry {
    /// The second factor (`SET-C11`). Signed-in users only.
    Security,
    /// The book requests (`SET-C10`). Signed-in users only.
    BookRequests,
    /// The theme (`SET-C1`).
    Appearance,
    /// The reader values (`SET-C4`).
    Reading,
    /// The app lock (`SET-C12`), by the rule of `LOCK-C11`.
    AppLock,
    /// The networks of the downloads (`SET-C8`).
    DownloadRules,
    /// The address of the server (`SET-C5`).
    Server,
    /// The version, the licences and the diagnostics (`SET-C14`).
    About,
}

/// What is true now, as the sources say it.
#[derive(Debug)]
pub struct Facts {
    /// The user of the session.
    pub user: Option<UserId>,
    /// The profile of `account`, which may still be of the user before.
    pub profile: ProfileState,
    /// The theme.
    pub theme: Theme,
    /// The sensitive-content choice.
    pub sensitive_content: SensitiveContent,
    /// The reader values.
    pub reader: ReaderValues,
    /// The switch of the app lock.
    pub lock: LockState,
    /// Whether the device can authenticate.
    pub screen_lock: ScreenLock,
    /// The host of the server.
    pub server_host: Option<String>,
}

/// The state of the settings hub.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// The profile card.
    pub card: Card,
    /// The entries that show, in the order of the list.
    pub entries: Vec<Entry>,
    /// The theme.
    pub theme: Theme,
    /// Whether sensitive content is shown.
    pub sensitive_content: SensitiveContent,
    /// The reader values.
    pub reader: ReaderValues,
    /// The host of the server, with the port when it is not the default one.
    pub server_host: Option<String>,
}

impl From<Facts> for State {
    fn from(facts: Facts) -> Self {
        Self {
            card: card_of(facts.user.as_ref(), &facts.profile),
            entries: entries_of(&facts),
            theme: facts.theme,
            sensitive_content: facts.sensitive_content,
            reader: facts.reader,
            server_host: facts.server_host,
        }
    }
}

fn card_of(user: Option<&UserId>, profile: &ProfileState) -> Card {
    let Some(user) = user else {
        return Card::Guest;
    };
    let known = profile.profile().filter(|known| known.user_id == *user);
    known.map_or(Card::Unnamed, |known| Card::Known(Known::from(known)))
}

fn entries_of(facts: &Facts) -> Vec<Entry> {
    let account = [Entry::Security, Entry::BookRequests];
    let account = account.into_iter().filter(|_| facts.user.is_some());
    let app_lock = lock_entry(facts.lock, facts.screen_lock);
    account
        .chain([Entry::Appearance, Entry::Reading])
        .chain(app_lock)
        .chain([Entry::DownloadRules, Entry::Server, Entry::About])
        .collect()
}

const fn lock_entry(lock: LockState, screen_lock: ScreenLock) -> Option<Entry> {
    match (lock, screen_lock) {
        (LockState::Disabled, ScreenLock::Absent) => None,
        _ => Some(Entry::AppLock),
    }
}
