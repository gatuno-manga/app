//! The MFA settings page when things cross: double commands, a close, a change of the session.

use std::sync::Arc;
use std::time::Duration;

use gatuno_authentication::MfaSettings;
use gatuno_authentication::adapters::SessionVisitors;
use gatuno_authentication::domain::{
    Code, Failure, MfaActivity, MfaFailure, MfaPhase, MfaSettingsState, Visitors as _,
};
use gatuno_http::endpoint;
use gatuno_session::{AuthState, Credentials, Token};
use serde_json::{Value, json};

use crate::common::{
    ADA, BOB, DISABLED, ENABLED, Rig, Script, codes, jwt, key, page, reply, run_paused, scripted,
    scripted_server, setting_up, settle, sign_in_as, status,
};

const CODE: &str = "123456";
const SUPERSEDED: MfaFailure = MfaFailure::Other(Failure::Superseded);
const LIMIT: Duration = Duration::from_secs(1);

#[test]
fn one_thing_runs_at_a_time() {
    run_paused(async {
        let (_rig, mut script, page) = page(ENABLED).await;
        page.reconfigure(CODE.to_owned());
        page.reconfigure(CODE.to_owned());
        page.disable(CODE.to_owned());
        reply(&mut script, endpoint::MFA_TOTP_DISABLE, turned_off()).await;
        page.begin_setup();
        let asked = script.next().await;
        settle().await;
        script.assert_quiet();
        asked.reply(201, &key());
        settle().await;
        page.confirm_setup(CODE.to_owned());
        page.confirm_setup(CODE.to_owned());
        // A cancel now could leave the second factor on with codes nobody saw.
        page.cancel_setup();
        assert_eq!(page.state().activity, MfaActivity::ConfirmingSetup);
        reply(&mut script, endpoint::MFA_TOTP_VERIFY_SETUP, (201, codes())).await;
        assert_eq!(page.state().phase, MfaPhase::BackupCodes);
        // Nothing but the user having saved them takes the codes away.
        page.begin_setup();
        page.cancel_setup();
        page.disable(CODE.to_owned());
        settle().await;
        script.assert_quiet();
        assert_eq!(page.backup_codes().len(), 2);
    });
}

fn turned_off() -> (u16, Value) {
    (201, json!({"enabled": false}))
}

/// Reconfigures, and lets the server answer the disable after `change`.
async fn between_the_steps(change: impl FnOnce(&Rig, &MfaSettings)) -> (Rig, Script, MfaSettings) {
    let (rig, mut script, page) = page(ENABLED).await;
    page.reconfigure(CODE.to_owned());
    let asked = script.next().await;
    assert_eq!(asked.request.url.path(), endpoint::MFA_TOTP_DISABLE);
    change(&rig, &page);
    let (status, body) = turned_off();
    asked.reply(status, &body);
    settle().await;
    (rig, script, page)
}

#[test]
fn a_page_closed_in_the_middle_of_a_reconfigure_starts_no_set_up() {
    run_paused(async {
        let (rig, mut script, _page) = between_the_steps(|_, page| page.close()).await;
        script.assert_quiet();
        // The next page says what the server says.
        let next = rig.auth.open_mfa_settings();
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(
            next.state(),
            MfaSettingsState::at(MfaPhase::Status(DISABLED))
        );
    });
}

#[test]
fn a_reconfigure_that_crosses_a_change_of_user_starts_no_set_up_for_the_next() {
    run_paused(async {
        let (_rig, mut script, page) = between_the_steps(|rig, _| sign_in_as(rig, BOB)).await;
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
        assert_eq!(
            page.state(),
            MfaSettingsState::at(MfaPhase::Status(ENABLED))
        );
        script.assert_quiet();
    });
}

fn assert_wiped(page: &MfaSettings) {
    assert_eq!(page.setup_secret(), None);
    assert_eq!(page.authenticator_link(), None);
    assert!(page.backup_codes().is_empty());
    assert!(format!("{page:?}").contains("shown: None"));
}

#[test]
fn the_close_wipes_what_is_shown_and_drops_the_answer() {
    run_paused(async {
        let (_rig, mut script, page) = setting_up().await;
        assert!(!format!("{page:?}").contains("shown: None"));
        page.confirm_setup(CODE.to_owned());
        let asked = script.next().await;
        page.close();
        assert_wiped(&page);
        asked.reply(201, &codes());
        settle().await;
        assert_wiped(&page);
        page.retry();
        page.begin_setup();
        settle().await;
        script.assert_quiet();
    });
}

#[test]
fn a_closed_page_does_not_follow_the_session() {
    run_paused(async {
        let (rig, mut script, page) = page(ENABLED).await;
        page.close();
        sign_in_as(&rig, BOB);
        settle().await;
        script.assert_quiet();
    });
}

/// Changes the session with `change` while a set-up is shown, and answers the page after it.
async fn changed(change: fn(&Rig)) -> (Rig, Script, MfaSettings) {
    let (rig, script, page) = setting_up().await;
    change(&rig);
    // Before any task has run.
    assert_eq!(page.setup_secret(), None);
    assert_ne!(page.state().phase, MfaPhase::Setup);
    settle().await;
    assert_wiped(&page);
    (rig, script, page)
}

#[test]
fn a_sign_out_wipes_the_page() {
    run_paused(async {
        let (rig, mut script, page) = changed(|rig| drop(rig.session.detach())).await;
        assert_eq!(rig.session.auth_state().current(), AuthState::SignedOut);
        assert_eq!(page.state(), MfaSettingsState::signed_out());
        assert_eq!(*page.watch().borrow(), MfaSettingsState::signed_out());
        script.assert_quiet();
    });
}

#[test]
fn another_user_gets_a_page_of_their_own() {
    run_paused(async {
        let (_rig, mut script, page) = changed(|rig| sign_in_as(rig, BOB)).await;
        assert_eq!(page.state(), MfaSettingsState::loading());
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
        assert_eq!(page.state().phase, MfaPhase::Status(ENABLED));
    });
}

#[test]
fn the_same_user_after_a_sign_out_starts_over() {
    run_paused(async {
        let (rig, mut script, page) = setting_up().await;
        // Both at once: the page sees one change, to the user it already had.
        rig.session.detach();
        sign_in_as(&rig, ADA);
        settle().await;
        assert_wiped(&page);
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(page.state().phase, MfaPhase::Status(DISABLED));
    });
}

#[test]
fn an_answer_that_crosses_a_change_of_user_is_dropped() {
    run_paused(async {
        let (rig, mut script, page) = page(DISABLED).await;
        page.begin_setup();
        let late = script.next().await;
        sign_in_as(&rig, BOB);
        late.reply(201, &key());
        settle().await;
        assert_wiped(&page);
        assert_eq!(page.state(), MfaSettingsState::loading());
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        // Nothing of the user before was sent for this one.
        script.assert_quiet();
    });
}

#[test]
fn a_command_for_the_user_before_is_not_sent_for_the_next() {
    run_paused(async {
        let (rig, mut script, page) = page(DISABLED).await;
        sign_in_as(&rig, BOB);
        // The page has not seen the change: a set-up sent now would be BOB's.
        page.begin_setup();
        settle().await;
        let next = script.next().await;
        assert_eq!(next.request.url.path(), endpoint::MFA_STATUS);
        script.assert_quiet();
    });
}

#[test]
fn other_roles_in_the_same_session_change_nothing() {
    run_paused(async {
        let (rig, mut script, page) = setting_up().await;
        let mut auth = rig.session.auth_state();
        let access = json!({"sub": ADA, "roles": ["user", "admin"], "exp": 4_000_000_000_u32});
        let origin = scripted_server().origin().clone();
        let (access, refresh) = (Token::new(jwt(&access)), Token::new("r"));
        let rotated = Credentials::new(origin, access, refresh);
        rig.session.store_rotated(rotated).expect("stored");
        assert!(auth.changed().await.is_some());
        settle().await;
        script.assert_quiet();
        assert_eq!(page.state().phase, MfaPhase::Setup);
        assert!(page.setup_secret().is_some());
    });
}

/// The page follows the session, so a test through it can pass for that reason alone. This asks
/// what a command that started before the change asks.
#[test]
fn a_visit_sends_nothing_in_another_session() {
    run_paused(async {
        let (rig, mut script) = scripted();
        sign_in_as(&rig, ADA);
        let visitors = SessionVisitors::new(Arc::clone(&rig.session), Arc::clone(&rig.http));
        let visit = visitors.visit().expect("a user");
        sign_in_as(&rig, BOB);
        let code = Code::check(CODE).expect("code");
        let begun = tokio::time::timeout(LIMIT, visit.begin()).await;
        assert_eq!(begun, Ok(Err(SUPERSEDED)));
        let off = tokio::time::timeout(LIMIT, visit.disable(&code)).await;
        assert_eq!(off, Ok(Err(SUPERSEDED)));
        script.assert_quiet();
        // The same user after a sign-out is another session too.
        let visit = visitors.visit().expect("a user");
        rig.session.detach();
        sign_in_as(&rig, BOB);
        let confirmed = tokio::time::timeout(LIMIT, visit.confirm(&code)).await;
        assert_eq!(confirmed, Ok(Err(SUPERSEDED)));
        script.assert_quiet();
    });
}
