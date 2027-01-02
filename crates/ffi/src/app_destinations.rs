//! `UniFFI` bindings of the `destinations` module of the app crate (#408): the two closed types
//! and, per destination, its mounting, its guard value and its "can be shown" mark.
//!
//! The functions only read the table of the app crate; they hold no logic. The ids cross as
//! Kotlin value classes (`crossing_newtypes!` in `core.rs`, ADR 0002). No variant or field is
//! named like a Kotlin standard type (`List`, `Map`, `Set`, `Result`, `Error`): the generated
//! code would shadow it, so the error destination is `Failure`.

use gatuno_app::destinations::{
    BrowseSort, Destination, Guard, LaunchFocus, LaunchIntent, Mounting, ReturnTarget, TABS,
};
use gatuno_core::{BookId, ChapterId};

/// The part of the browse tab that takes the focus when the tab opens.
#[uniffi::remote(Enum)]
pub enum LaunchFocus {
    /// The search field.
    Search,
}

/// The eight sorts the browse tab offers.
#[uniffi::remote(Enum)]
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

/// What a screen asks the browse tab to do when it opens it.
#[uniffi::remote(Record)]
pub struct LaunchIntent {
    /// Where to put the keyboard focus.
    pub focus: Option<LaunchFocus>,
    /// The sort to preset.
    pub sort: Option<BrowseSort>,
}

/// Where the user is sent back to after signing in.
#[uniffi::remote(Enum)]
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

/// Where the app can be. The MFA challenge token is not an input.
#[uniffi::remote(Enum)]
pub enum Destination {
    /// The home screen.
    Home,
    /// The library.
    Library,
    /// The browse tab.
    Browse {
        /// What to do when it opens.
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
    /// The MFA challenge screen.
    MfaChallenge {
        /// Where to go after the challenge.
        return_to: Option<ReturnTarget>,
    },
    /// The settings hub.
    SettingsHub,
    /// The appearance page, with the theme.
    Appearance,
    /// The page of the reader values.
    Reading,
    /// The download rules.
    DownloadRules,
    /// The app lock settings.
    AppLock,
    /// The MFA settings.
    MfaSettings,
    /// The profile.
    Profile,
    /// The certificates page.
    Certificates,
    /// The about page, with the log export.
    About,
    /// The requests list.
    RequestsList,
    /// The request form.
    RequestForm,
    /// The welcome screen.
    Welcome,
    /// The error destination.
    Failure,
}

/// Where a destination is mounted.
#[uniffi::remote(Enum)]
pub enum Mounting {
    /// A root of the tab bar or rail.
    Tab,
    /// Pushed on the stack of the current tab.
    PushedInTab,
    /// Outside the tabs, over them.
    OutsideTabs,
}

/// Who may open a destination.
#[uniffi::remote(Enum)]
pub enum Guard {
    /// Guests and signed-in users.
    Open,
    /// Signed-in users only.
    SignedInOnly,
}

/// The tab destinations, in the order of the bar.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and uniffi reads the item"
)]
pub(crate) fn tab_destinations() -> Vec<Destination> {
    TABS.to_vec()
}

/// Where `destination` is mounted.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and uniffi reads the item"
)]
pub(crate) const fn destination_mounting(destination: &Destination) -> Mounting {
    destination.mounting()
}

/// Who may open `destination`.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and uniffi reads the item"
)]
pub(crate) const fn destination_guard(destination: &Destination) -> Guard {
    destination.guard()
}

/// Whether `destination` is a detail of the settings hub.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and uniffi reads the item"
)]
pub(crate) const fn destination_is_settings_detail(destination: &Destination) -> bool {
    destination.is_settings_detail()
}

/// Whether the app has a screen for `destination`.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and uniffi reads the item"
)]
pub(crate) const fn destination_can_be_shown(destination: &Destination) -> bool {
    destination.can_be_shown()
}

#[cfg(test)]
mod tests {
    use gatuno_app::destinations::{
        BrowseSort, Destination, LaunchFocus, LaunchIntent, ReturnTarget,
    };
    use gatuno_core::{BookId, ChapterId};
    use uniffi::{Lift, Lower};

    use crate::UniFfiTag;

    const SAMPLE: &str = "123e4567-e89b-12d3-a456-426614174000";

    fn authentication_screens(target: Option<ReturnTarget>) -> [Destination; 3] {
        [
            Destination::SignIn {
                return_to: target.clone(),
            },
            Destination::SignUp {
                return_to: target.clone(),
            },
            Destination::MfaChallenge { return_to: target },
        ]
    }

    fn crossed(destination: &Destination) -> Destination {
        let mut buffer = Vec::new();
        <Destination as Lower<UniFfiTag>>::write(destination.clone(), &mut buffer);
        <Destination as Lift<UniFfiTag>>::try_read(&mut buffer.as_slice()).unwrap()
    }

    fn return_targets() -> [Option<ReturnTarget>; 6] {
        [
            None,
            Some(ReturnTarget::RequestsList),
            Some(ReturnTarget::RequestForm),
            Some(ReturnTarget::BookDetails {
                book_id: BookId::new(SAMPLE).unwrap(),
            }),
            Some(ReturnTarget::Profile),
            Some(ReturnTarget::MfaSettings),
        ]
    }

    fn with_ids_and_intents() -> Vec<Destination> {
        let intent = LaunchIntent {
            focus: Some(LaunchFocus::Search),
            sort: Some(BrowseSort::PublishedOldest),
        };
        let chapter_id = ChapterId::new(SAMPLE).unwrap();
        vec![
            Destination::Browse {
                launch: LaunchIntent::default(),
            },
            Destination::Browse { launch: intent },
            Destination::BookDetails {
                book_id: BookId::new(SAMPLE).unwrap(),
            },
            Destination::Reader {
                chapter_id: chapter_id.clone(),
                page: None,
            },
            Destination::Reader {
                chapter_id,
                page: Some(u32::MAX),
            },
        ]
    }

    fn one_of_each_kind_of_input() -> Vec<Destination> {
        let mut destinations = with_ids_and_intents();
        destinations.extend([
            Destination::Home,
            Destination::Library,
            Destination::SettingsHub,
            Destination::Appearance,
            Destination::Reading,
            Destination::DownloadRules,
            Destination::AppLock,
            Destination::MfaSettings,
            Destination::Profile,
            Destination::Certificates,
            Destination::About,
            Destination::RequestsList,
            Destination::RequestForm,
            Destination::Welcome,
            Destination::Failure,
        ]);
        destinations.extend(
            return_targets()
                .into_iter()
                .flat_map(authentication_screens),
        );
        destinations
    }

    #[test]
    fn a_destination_with_each_kind_of_input_crosses_and_back_unchanged() {
        let destinations = one_of_each_kind_of_input();
        assert!(
            destinations
                .iter()
                .all(|destination| crossed(destination) == *destination)
        );
    }

    #[test]
    fn the_functions_answer_what_the_table_says() {
        use gatuno_app::destinations::{Guard, Mounting};
        let profile = Destination::Profile;
        assert_eq!(super::destination_mounting(&profile), Mounting::PushedInTab);
        assert_eq!(super::destination_guard(&profile), Guard::SignedInOnly);
        assert!(super::destination_is_settings_detail(&profile));
        assert!(super::destination_can_be_shown(&profile));
        assert!(!super::destination_can_be_shown(&Destination::Certificates));
        assert_eq!(super::tab_destinations().len(), 3);
    }
}
