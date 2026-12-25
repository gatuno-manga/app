//! The profile card (`SET-C9`).

use gatuno_settings::domain::{Card, Entry};

use super::rig::{ANA, BRUNO, Rig, known, offline, real, server_of, until};

#[test]
fn a_guest_has_the_guest_card() {
    let (_port, rig) = real(async { offline(None) });
    assert_eq!(rig.settings.open_hub().state().card, Card::Guest);
}

#[test]
fn a_user_is_unnamed_until_the_profile_comes() {
    real(async {
        let (_port, rig) = offline(Some(ANA));
        assert_eq!(rig.settings.open_hub().state().card, Card::Unnamed);
        let api = server_of(ANA).await;
        let rig = Rig::on(&api.uri(), Some(ANA));
        let screen = rig.settings.open_hub();
        until(&screen, |state| state.card == known(ANA)).await;
    });
}

#[test]
fn a_sign_in_and_a_sign_out_change_the_card_while_the_hub_is_open() {
    real(async {
        let api = server_of(ANA).await;
        let rig = Rig::on(&api.uri(), None);
        let screen = rig.settings.open_hub();
        rig.sign_in(ANA);
        until(&screen, |state| state.card == known(ANA)).await;
        rig.sign_out();
        until(&screen, |state| state.card == Card::Guest).await;
    });
}

/// Read in the same turn as the change, when `account` still has the profile of Ana.
#[test]
fn nothing_of_a_user_shows_after_a_change_of_user() {
    real(async {
        let api = server_of(ANA).await;
        let rig = Rig::on(&api.uri(), Some(ANA));
        let screen = rig.settings.open_hub();
        until(&screen, |state| state.card == known(ANA)).await;
        rig.sign_in(BRUNO);
        assert_eq!(screen.state().card, Card::Unnamed);
        assert_eq!(screen.watch().borrow().card, Card::Unnamed);
        rig.sign_out();
        let state = screen.state();
        assert_eq!(state.card, Card::Guest);
        assert!(!state.entries.contains(&Entry::Security));
    });
}

#[test]
fn the_debug_text_of_a_state_names_nobody() {
    real(async {
        let api = server_of(ANA).await;
        let rig = Rig::on(&api.uri(), Some(ANA));
        let screen = rig.settings.open_hub();
        let state = until(&screen, |state| state.card == known(ANA)).await;
        let text = format!("{state:?}");
        assert!(!text.contains("Ana") && !text.contains("example.com"));
    });
}
