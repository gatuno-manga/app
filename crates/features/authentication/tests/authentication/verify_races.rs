//! Verifies that cross: a double one, a close, a sign-out, another sign-in, a later challenge.

use gatuno_authentication::Challenge;
use gatuno_authentication::domain::{
    ChallengeFailure, ChallengeOutcome, ChallengeState, Failure, SignInOutcome,
};
use serde_json::{Value, json};

use crate::common::{
    ADA, BOB, answered, challenge_token, challenged, mfa, pending, refused, run_paused, scripted,
    settle, sign_in_as, sign_in_input, tokens,
};

const CODE: &str = "123456";
const SUPERSEDED: ChallengeOutcome =
    ChallengeOutcome::Failed(ChallengeFailure::Other(Failure::Superseded));
const NO_CHALLENGE: ChallengeOutcome = ChallengeOutcome::Failed(ChallengeFailure::NoChallenge);

#[test]
fn a_double_verify_sends_one_request() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        screen.verify(CODE.to_owned());
        let asked = script.next().await;
        screen.verify("654321".to_owned());
        screen.verify(String::new());
        settle().await;
        script.assert_quiet();
        assert_eq!(screen.state(), ChallengeState::busy());
        asked.reply(201, &tokens(ADA));
        settle().await;
        let wanted = ChallengeState::ended(ChallengeOutcome::SignedIn);
        assert_eq!(screen.state(), wanted);
        assert_eq!(rig.session.saved_sign_ins().current(), 1);
    });
}

#[test]
fn the_close_clears_the_challenge_and_drops_the_answer() {
    let expired = refused(401, "Invalid MFA challenge token");
    for (status, body) in [(201, tokens(ADA)), expired] {
        run_paused(closed_before(status, body));
    }
}

async fn closed_before(status: u16, body: Value) {
    let (rig, mut script) = challenged(&challenge_token("one")).await;
    let screen = rig.auth.open_mfa_challenge();
    screen.verify(CODE.to_owned());
    let asked = script.next().await;
    screen.close();
    asked.reply(status, &body);
    settle().await;
    rig.assert_untouched();
    assert_eq!(rig.auth.challenge(), Challenge::Missing);
    assert_eq!(rig.auth.open_sign_in().take_notice(), None);
    screen.verify(CODE.to_owned());
    let next = rig.auth.open_mfa_challenge();
    assert_eq!(next.state(), ChallengeState::ended(NO_CHALLENGE));
    next.verify(CODE.to_owned());
    settle().await;
    script.assert_quiet();
}

#[test]
fn a_dropped_screen_clears_the_challenge() {
    run_paused(async {
        let (rig, _script) = challenged(&challenge_token("one")).await;
        drop(rig.auth.open_mfa_challenge());
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn a_screen_dropped_late_leaves_the_next_challenge() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let old = rig.auth.open_mfa_challenge();
        let second = challenge_token("two");
        answered(&rig, &mut script, (201, mfa(&second))).await;
        // The old screen is for the old challenge only.
        old.verify(CODE.to_owned());
        settle().await;
        script.assert_quiet();
        assert_eq!(old.state(), ChallengeState::ended(NO_CHALLENGE));
        old.close();
        drop(old);
        assert_eq!(rig.auth.challenge(), pending(&second));
    });
}

#[test]
fn an_expired_answer_for_an_old_challenge_leaves_the_next_one() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let old = rig.auth.open_mfa_challenge();
        old.verify(CODE.to_owned());
        let late = script.next().await;
        let second = challenge_token("two");
        answered(&rig, &mut script, (201, mfa(&second))).await;
        let (status, body) = refused(401, "Invalid MFA challenge token");
        late.reply(status, &body);
        settle().await;
        assert_eq!(rig.auth.challenge(), pending(&second));
        assert_eq!(rig.auth.open_sign_in().take_notice(), None);
    });
}

#[test]
fn an_answer_after_a_sign_out_is_dropped() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        let asked = script.next().await;
        rig.session.detach();
        asked.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state().outcome, Some(SUPERSEDED));
        rig.assert_untouched();
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn an_answer_after_another_user_signed_in_is_dropped() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        let asked = script.next().await;
        sign_in_as(&rig, BOB);
        asked.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state().outcome, Some(SUPERSEDED));
        assert_eq!(rig.user().as_deref(), Some(BOB));
    });
}

#[test]
fn a_newer_sign_in_of_the_same_user_wins() {
    run_paused(async {
        // The session does not change, so only the order of the attempts tells.
        let (rig, mut script) = scripted();
        sign_in_as(&rig, ADA);
        let token = challenge_token("one");
        answered(&rig, &mut script, (201, mfa(&token))).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        let late = script.next().await;
        let outcome = answered(&rig, &mut script, (201, tokens(ADA))).await;
        assert_eq!(outcome, SignInOutcome::SignedIn);
        late.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state().outcome, Some(SUPERSEDED));
        assert_eq!(rig.session.saved_sign_ins().current(), 2);
    });
}

#[test]
fn an_older_sign_in_does_not_replace_a_verified_one() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let slow = rig.auth.open_sign_in();
        slow.submit(sign_in_input());
        let late = script.next().await;
        let token = challenge_token("one");
        answered(&rig, &mut script, (201, mfa(&token))).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        script.next().await.reply(201, &tokens(ADA));
        settle().await;
        late.reply(401, &json!({}));
        settle().await;
        let wanted = SignInOutcome::Failed(Failure::Superseded);
        assert_eq!(slow.state().outcome, Some(wanted));
        assert_eq!(rig.user().as_deref(), Some(ADA));
    });
}

#[test]
fn a_screen_kept_open_still_verifies_and_a_late_subscriber_sees_the_end() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        drop(screen.watch());
        settle().await;
        screen.verify(CODE.to_owned());
        script.next().await.reply(201, &tokens(ADA));
        settle().await;
        let wanted = ChallengeState::ended(ChallengeOutcome::SignedIn);
        assert_eq!(*screen.watch().borrow(), wanted);
    });
}
