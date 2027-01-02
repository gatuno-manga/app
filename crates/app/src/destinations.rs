//! The destination table and its guards (#408).
//!
//! One closed type lists every place the app can be, with its typed inputs. For each variant the
//! table says where it is mounted, whether a guest may reach it, whether it is a detail of the
//! settings hub and whether it can be shown. Features declare none of this, and the guard is one
//! function of a destination and an auth state.
//!
//! A destination carries what its screen needs to be built again after process death, and no
//! secret: the MFA challenge token stays in memory in `gatuno-authentication` (#406), so the
//! challenge destination carries its return target only. The types hold no float and no Boolean.

use gatuno_core::{BookId, ChapterId};

/// What a screen asks the browse tab to do when it opens it (`BOOK-C10`).
///
/// A field that is `None` leaves the tab as it is. Both `None` is "no intent".
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LaunchIntent {
    /// Where to put the keyboard focus.
    pub focus: Option<LaunchFocus>,
    /// The sort to preset.
    pub sort: Option<BrowseSort>,
}

/// The part of the browse tab that takes the focus when the tab opens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchFocus {
    /// The search field.
    Search,
}

/// The eight sorts the browse tab offers (`BOOK-C4`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrowseSort {
    /// Added, newest first.
    AddedNewest,
    /// Added, oldest first.
    AddedOldest,
    /// Title, A to Z.
    TitleAscending,
    /// Title, Z to A.
    TitleDescending,
    /// Updated, newest first.
    UpdatedNewest,
    /// Updated, oldest first.
    UpdatedOldest,
    /// Published, newest first.
    PublishedNewest,
    /// Published, oldest first.
    PublishedOldest,
}

/// Where the user is sent back to after signing in.
///
/// It lists only the destinations a user can be sent back to, so an authentication screen is not
/// one and the type is not recursive.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReturnTarget {
    /// The requests list.
    RequestsList,
    /// The request form.
    RequestForm,
    /// The details of a book.
    BookDetails {
        /// The book.
        book_id: BookId,
    },
    /// The profile.
    Profile,
    /// The MFA settings.
    MfaSettings,
}

impl ReturnTarget {
    /// The destination this target stands for.
    #[must_use]
    pub fn destination(&self) -> Destination {
        match self {
            Self::RequestsList => Destination::RequestsList,
            Self::RequestForm => Destination::RequestForm,
            Self::BookDetails { book_id } => Destination::BookDetails {
                book_id: book_id.clone(),
            },
            Self::Profile => Destination::Profile,
            Self::MfaSettings => Destination::MfaSettings,
        }
    }

    /// The target for `destination`, or `None` when it is not one a user can be sent back to.
    #[must_use]
    pub fn of(destination: &Destination) -> Option<Self> {
        match destination {
            Destination::RequestsList => Some(Self::RequestsList),
            Destination::RequestForm => Some(Self::RequestForm),
            Destination::BookDetails { book_id } => Some(Self::BookDetails {
                book_id: book_id.clone(),
            }),
            Destination::Profile => Some(Self::Profile),
            Destination::MfaSettings => Some(Self::MfaSettings),
            Destination::Home
            | Destination::Library
            | Destination::Browse { .. }
            | Destination::Reader { .. }
            | Destination::SignIn { .. }
            | Destination::SignUp { .. }
            | Destination::MfaChallenge { .. }
            | Destination::SettingsHub
            | Destination::Appearance
            | Destination::Reading
            | Destination::DownloadRules
            | Destination::AppLock
            | Destination::Certificates
            | Destination::About
            | Destination::Welcome
            | Destination::Failure => None,
        }
    }
}

/// Where the app can be. A closed type: no feature crate declares a destination.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Destination {
    /// The home screen, the first tab.
    Home,
    /// The library, the second tab.
    Library,
    /// The browse tab, the third.
    Browse {
        /// What to do when it opens; the empty intent when nothing.
        launch: LaunchIntent,
    },
    /// The details of a book.
    BookDetails {
        /// The book.
        book_id: BookId,
    },
    /// The chapter reader.
    Reader {
        /// The chapter.
        chapter_id: ChapterId,
        /// The page to start on. With none the chapter opens where it was left (`READ-R1`).
        page: Option<u32>,
    },
    /// The sign-in screen.
    SignIn {
        /// Where to go after signing in.
        return_to: Option<ReturnTarget>,
    },
    /// The sign-up screen.
    SignUp {
        /// Where to go after signing up.
        return_to: Option<ReturnTarget>,
    },
    /// The MFA challenge screen. The challenge token is not an input (#406).
    MfaChallenge {
        /// Where to go after the challenge.
        return_to: Option<ReturnTarget>,
    },
    /// The settings hub.
    SettingsHub,
    /// The appearance page with the theme (`SET-C1`), a detail of the settings hub.
    Appearance,
    /// The page of the reader values (`SET-C4`), a detail of the settings hub.
    Reading,
    /// The download rules, a detail of the settings hub.
    DownloadRules,
    /// The app lock settings, a detail of the settings hub.
    AppLock,
    /// The MFA settings, a detail of the settings hub.
    MfaSettings,
    /// The profile, a detail of the settings hub.
    Profile,
    /// The certificates page, a detail of the settings hub.
    Certificates,
    /// The about page with the log export (`SET-C14`), a detail of the settings hub.
    About,
    /// The requests list.
    RequestsList,
    /// The request form.
    RequestForm,
    /// The welcome screen (first server set-up).
    Welcome,
    /// The error destination: what `open` answers for a destination that cannot be shown.
    Failure,
}

/// Where a destination is mounted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mounting {
    /// A root of the tab bar or rail.
    Tab,
    /// Pushed on the stack of the current tab.
    PushedInTab,
    /// Outside the tabs, over them.
    OutsideTabs,
}

/// Who may open a destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Guard {
    /// Guests and signed-in users.
    Open,
    /// Signed-in users only.
    SignedInOnly,
}

/// The auth state the guard reads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AuthStatus {
    /// No signed-in user.
    SignedOut,
    /// A signed-in user.
    SignedIn,
}

/// The tab destinations, in the order of the bar, home first (`HOME-C13`).
pub const TABS: [Destination; 3] = [
    Destination::Home,
    Destination::Library,
    Destination::Browse {
        launch: LaunchIntent {
            focus: None,
            sort: None,
        },
    },
];

impl Destination {
    /// Where this destination is mounted.
    #[must_use]
    pub const fn mounting(&self) -> Mounting {
        match self {
            Self::Home | Self::Library | Self::Browse { .. } => Mounting::Tab,
            Self::BookDetails { .. }
            | Self::SettingsHub
            | Self::Appearance
            | Self::Reading
            | Self::DownloadRules
            | Self::AppLock
            | Self::About
            | Self::MfaSettings
            | Self::Profile
            | Self::Certificates
            | Self::RequestsList
            | Self::RequestForm => Mounting::PushedInTab,
            Self::Reader { .. }
            | Self::SignIn { .. }
            | Self::SignUp { .. }
            | Self::MfaChallenge { .. }
            | Self::Welcome
            | Self::Failure => Mounting::OutsideTabs,
        }
    }

    /// Who may open this destination (`AUTH-R4`, `SET-R4`, `SET-R5`, `USER-R2`, `REQ-G3`).
    #[must_use]
    #[expect(
        clippy::excessive_nesting,
        reason = "rustfmt wraps the long or-pattern of the signed-in-only arm in a block"
    )]
    pub const fn guard(&self) -> Guard {
        match self {
            Self::MfaSettings | Self::Profile | Self::RequestsList | Self::RequestForm => {
                Guard::SignedInOnly
            }
            Self::Home
            | Self::Library
            | Self::Browse { .. }
            | Self::BookDetails { .. }
            | Self::Reader { .. }
            | Self::SignIn { .. }
            | Self::SignUp { .. }
            | Self::MfaChallenge { .. }
            | Self::SettingsHub
            | Self::Appearance
            | Self::Reading
            | Self::DownloadRules
            | Self::AppLock
            | Self::About
            | Self::Certificates
            | Self::Welcome
            | Self::Failure => Guard::Open,
        }
    }

    /// Whether this is a detail of the settings hub, which the list-detail layout reads (#594).
    #[must_use]
    pub const fn is_settings_detail(&self) -> bool {
        match self {
            Self::Appearance
            | Self::Reading
            | Self::DownloadRules
            | Self::AppLock
            | Self::About
            | Self::MfaSettings
            | Self::Profile
            | Self::Certificates => true,
            Self::Home
            | Self::Library
            | Self::Browse { .. }
            | Self::BookDetails { .. }
            | Self::Reader { .. }
            | Self::SignIn { .. }
            | Self::SignUp { .. }
            | Self::MfaChallenge { .. }
            | Self::SettingsHub
            | Self::RequestsList
            | Self::RequestForm
            | Self::Welcome
            | Self::Failure => false,
        }
    }

    /// Whether the app has a screen for this destination; `open` answers the error destination
    /// when not (#551). The certificates screen is not built: the task that builds it marks it
    /// "yes" when #434 keeps the feature.
    #[must_use]
    pub const fn can_be_shown(&self) -> bool {
        match self {
            Self::Certificates => false,
            Self::Home
            | Self::Library
            | Self::Browse { .. }
            | Self::BookDetails { .. }
            | Self::Reader { .. }
            | Self::SignIn { .. }
            | Self::SignUp { .. }
            | Self::MfaChallenge { .. }
            | Self::SettingsHub
            | Self::Appearance
            | Self::Reading
            | Self::DownloadRules
            | Self::AppLock
            | Self::About
            | Self::MfaSettings
            | Self::Profile
            | Self::RequestsList
            | Self::RequestForm
            | Self::Welcome
            | Self::Failure => true,
        }
    }
}

/// What the guard lets `asked` become under `auth`: the destination itself, or sign-in with the
/// asked destination as the return target when a guest asks for a signed-in-only one.
#[must_use]
pub fn guard(asked: &Destination, auth: AuthStatus) -> Destination {
    match (asked.guard(), auth) {
        (Guard::SignedInOnly, AuthStatus::SignedOut) => Destination::SignIn {
            return_to: ReturnTarget::of(asked),
        },
        (Guard::Open, _) | (Guard::SignedInOnly, AuthStatus::SignedIn) => asked.clone(),
    }
}
