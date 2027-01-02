//! The destination table (#408): every destination with its mounting, guard, settings-detail and
//! can-be-shown marks, the guard function, and the return targets.

#![cfg(test)]

use gatuno_app::destinations::{
    AuthStatus, BrowseSort, Destination, Guard, LaunchFocus, LaunchIntent, Mounting, ReturnTarget,
    TABS, guard,
};
use gatuno_core::{BookId, ChapterId};

const SAMPLE: &str = "123e4567-e89b-12d3-a456-426614174000";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mark {
    Present,
    Absent,
}

impl From<bool> for Mark {
    fn from(value: bool) -> Self {
        [Self::Absent, Self::Present]
            .get(usize::from(value))
            .copied()
            .unwrap_or(Self::Absent)
    }
}

/// The marks the issue lists for one destination.
struct Marks {
    destination: Destination,
    mounting: Mounting,
    guard: Guard,
    settings_detail: Mark,
    can_be_shown: Mark,
}

fn browse() -> Destination {
    Destination::Browse {
        launch: LaunchIntent::default(),
    }
}

const fn sign_in() -> Destination {
    Destination::SignIn { return_to: None }
}

const fn row(destination: Destination, mounting: Mounting, guard: Guard) -> Marks {
    Marks {
        destination,
        mounting,
        guard,
        settings_detail: Mark::Absent,
        can_be_shown: Mark::Present,
    }
}

fn detail(destination: Destination, guard: Guard) -> Marks {
    Marks {
        settings_detail: Mark::Present,
        ..row(destination, Mounting::PushedInTab, guard)
    }
}

fn tabs_and_screens() -> Vec<Marks> {
    let book_id = BookId::new(SAMPLE).unwrap();
    let chapter_id = ChapterId::new(SAMPLE).unwrap();
    vec![
        row(Destination::Home, Mounting::Tab, Guard::Open),
        row(Destination::Library, Mounting::Tab, Guard::Open),
        row(browse(), Mounting::Tab, Guard::Open),
        row(
            Destination::BookDetails { book_id },
            Mounting::PushedInTab,
            Guard::Open,
        ),
        row(
            Destination::Reader {
                chapter_id,
                page: None,
            },
            Mounting::OutsideTabs,
            Guard::Open,
        ),
    ]
}

fn authentication_and_app() -> Vec<Marks> {
    let outside = |destination| row(destination, Mounting::OutsideTabs, Guard::Open);
    vec![
        outside(sign_in()),
        outside(Destination::SignUp { return_to: None }),
        outside(Destination::MfaChallenge { return_to: None }),
        outside(Destination::Welcome),
        outside(Destination::Failure),
    ]
}

fn settings_and_requests() -> Vec<Marks> {
    vec![
        row(Destination::SettingsHub, Mounting::PushedInTab, Guard::Open),
        detail(Destination::Appearance, Guard::Open),
        detail(Destination::Reading, Guard::Open),
        detail(Destination::DownloadRules, Guard::Open),
        detail(Destination::AppLock, Guard::Open),
        detail(Destination::MfaSettings, Guard::SignedInOnly),
        detail(Destination::Profile, Guard::SignedInOnly),
        Marks {
            can_be_shown: Mark::Absent,
            ..detail(Destination::Certificates, Guard::Open)
        },
        detail(Destination::About, Guard::Open),
        row(
            Destination::RequestsList,
            Mounting::PushedInTab,
            Guard::SignedInOnly,
        ),
        row(
            Destination::RequestForm,
            Mounting::PushedInTab,
            Guard::SignedInOnly,
        ),
    ]
}

/// Every destination once.
fn table() -> Vec<Marks> {
    let mut all = tabs_and_screens();
    all.extend(authentication_and_app());
    all.extend(settings_and_requests());
    all
}

fn destinations_where(keep: impl Fn(&Marks) -> bool) -> Vec<Destination> {
    table()
        .into_iter()
        .filter(keep)
        .map(|marks| marks.destination)
        .collect()
}

#[test]
fn every_destination_has_its_marks() {
    for marks in table() {
        let destination = &marks.destination;
        assert_eq!(destination.mounting(), marks.mounting, "{destination:?}");
        assert_eq!(destination.guard(), marks.guard, "{destination:?}");
        assert_eq!(
            Mark::from(destination.is_settings_detail()),
            marks.settings_detail,
            "{destination:?}"
        );
        assert_eq!(
            Mark::from(destination.can_be_shown()),
            marks.can_be_shown,
            "{destination:?}"
        );
    }
}

#[test]
fn only_certificates_cannot_be_shown() {
    let hidden = destinations_where(|marks| marks.can_be_shown == Mark::Absent);
    assert_eq!(hidden, [Destination::Certificates]);
}

#[test]
fn the_settings_pages_are_marked_as_details_of_the_hub() {
    let details = destinations_where(|marks| marks.settings_detail == Mark::Present);
    assert_eq!(
        details,
        [
            Destination::Appearance,
            Destination::Reading,
            Destination::DownloadRules,
            Destination::AppLock,
            Destination::MfaSettings,
            Destination::Profile,
            Destination::Certificates,
            Destination::About,
        ]
    );
}

#[test]
fn the_tabs_are_home_library_browse_in_order() {
    assert_eq!(TABS, [Destination::Home, Destination::Library, browse()]);
    let tabs = destinations_where(|marks| marks.mounting == Mounting::Tab);
    assert_eq!(tabs, TABS);
    assert!(TABS.iter().all(|tab| tab.guard() == Guard::Open));
}

#[test]
fn a_signed_in_user_gets_every_destination_unchanged() {
    for marks in table() {
        let answer = guard(&marks.destination, AuthStatus::SignedIn);
        assert_eq!(answer, marks.destination);
    }
}

#[test]
fn a_guest_gets_every_open_destination_unchanged() {
    for destination in destinations_where(|marks| marks.guard == Guard::Open) {
        assert_eq!(guard(&destination, AuthStatus::SignedOut), destination);
    }
}

#[test]
fn the_signed_in_only_destinations_are_the_four_the_rows_name() {
    let listed = destinations_where(|marks| marks.guard == Guard::SignedInOnly);
    assert_eq!(
        listed,
        [
            Destination::MfaSettings,
            Destination::Profile,
            Destination::RequestsList,
            Destination::RequestForm,
        ]
    );
}

#[test]
fn a_guest_asking_a_signed_in_only_destination_gets_sign_in_with_it_as_return_target() {
    let answers = [
        (Destination::MfaSettings, ReturnTarget::MfaSettings),
        (Destination::Profile, ReturnTarget::Profile),
        (Destination::RequestsList, ReturnTarget::RequestsList),
        (Destination::RequestForm, ReturnTarget::RequestForm),
    ];
    for (asked, target) in answers {
        assert_eq!(target.destination(), asked);
        let expected = Destination::SignIn {
            return_to: Some(target),
        };
        assert_eq!(guard(&asked, AuthStatus::SignedOut), expected);
    }
}

#[test]
fn every_signed_in_only_destination_is_a_valid_return_target() {
    for destination in destinations_where(|marks| marks.guard == Guard::SignedInOnly) {
        assert!(ReturnTarget::of(&destination).is_some(), "{destination:?}");
    }
}

#[test]
fn an_authentication_screen_is_not_a_return_target() {
    let screens = [
        sign_in(),
        Destination::SignUp { return_to: None },
        Destination::MfaChallenge { return_to: None },
    ];
    assert!(
        screens
            .iter()
            .all(|screen| ReturnTarget::of(screen).is_none())
    );
}

#[test]
fn return_targets_round_trip_through_their_destination() {
    let targets = [
        ReturnTarget::RequestsList,
        ReturnTarget::RequestForm,
        ReturnTarget::BookDetails {
            book_id: BookId::new(SAMPLE).unwrap(),
        },
        ReturnTarget::Profile,
        ReturnTarget::MfaSettings,
    ];
    for target in targets {
        assert_eq!(ReturnTarget::of(&target.destination()), Some(target));
    }
}

#[test]
fn only_the_listed_destinations_are_return_targets() {
    let listed = destinations_where(|marks| ReturnTarget::of(&marks.destination).is_some());
    assert_eq!(
        listed,
        [
            Destination::BookDetails {
                book_id: BookId::new(SAMPLE).unwrap()
            },
            Destination::MfaSettings,
            Destination::Profile,
            Destination::RequestsList,
            Destination::RequestForm,
        ]
    );
}

#[test]
fn the_guard_leaves_sign_in_alone_for_a_guest() {
    assert_eq!(guard(&sign_in(), AuthStatus::SignedOut), sign_in());
}

#[test]
fn a_launch_intent_is_data_of_the_browse_destination() {
    let intent = LaunchIntent {
        focus: Some(LaunchFocus::Search),
        sort: Some(BrowseSort::TitleAscending),
    };
    let asked = Destination::Browse { launch: intent };
    assert_eq!(guard(&asked, AuthStatus::SignedOut), asked);
    assert_ne!(asked, browse());
}
