//! The pending MFA challenge: what replaces it, what clears it, and when it is over.

use std::time::Duration;

use gatuno_authentication::Challenge;
use gatuno_authentication::domain::{Failure, SignInOutcome};
use gatuno_session::{Credentials, Token};
use serde_json::{Value, json};

use crate::common::{
    ADA, BOB, Rig, Script, challenge_token, mfa, pending, run_paused, scripted, scripted_server,
    settle, sign_up_input, tokens,
};

/// Signs in on a new screen with the server answering `status` and `body`.
async fn answered(rig: &Rig, script: &mut Script, (status, body): (u16, Value)) -> SignInOutcome {
    let (outcome, ()) = tokio::join!(rig.sign_in(), async {
        script.next().await.reply(status, &body);
    });
    outcome
}

/// A rig that holds the challenge `token`.
async fn challenged(token: &str) -> (Rig, Script) {
    let (rig, mut script) = scripted();
    let outcome = answered(&rig, &mut script, (201, mfa(token))).await;
    assert_eq!(outcome, SignInOutcome::MfaRequired);
    assert_eq!(rig.auth.challenge(), pending(token));
    (rig, script)
}

#[test]
fn a_later_challenge_replaces_it() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let second = challenge_token("two");
        answered(&rig, &mut script, (201, mfa(&second))).await;
        assert_eq!(rig.auth.challenge(), pending(&second));
    });
}

#[test]
fn a_sign_in_clears_it() {
    run_paused(async {
        let (rig, mut script) = scripted();
        // The user signs in again as the one who is: the session does not change, so only the
        // clear can remove the challenge.
        sign_in_as(&rig, ADA);
        let token = challenge_token("one");
        answered(&rig, &mut script, (201, mfa(&token))).await;
        assert_eq!(rig.auth.challenge(), pending(&token));
        let outcome = answered(&rig, &mut script, (201, tokens(ADA))).await;
        assert_eq!(outcome, SignInOutcome::SignedIn);
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn a_failed_sign_in_clears_it() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let outcome = answered(&rig, &mut script, (401, json!({}))).await;
        assert_eq!(outcome, SignInOutcome::Failed(Failure::InvalidCredentials));
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn a_form_with_an_error_and_a_refused_creation_leave_it() {
    run_paused(async {
        let token = challenge_token("one");
        let (rig, mut script) = challenged(&token).await;
        let screen = rig.auth.open_sign_up();
        screen.submit(gatuno_authentication::domain::SignUpInput {
            confirmation: String::new(),
            ..sign_up_input()
        });
        screen.submit(sign_up_input());
        script.next().await.reply(400, &json!({}));
        settle().await;
        assert_eq!(rig.auth.challenge(), pending(&token));
    });
}

/// Signs `user` in behind the crate's back.
fn sign_in_as(rig: &Rig, user: &str) {
    let answer = tokens(user);
    let token = |field: &str| Token::new(answer[field].as_str().expect("token"));
    let server = scripted_server().origin().clone();
    let held = Credentials::new(server, token("accessToken"), token("refreshToken"));
    rig.session.store_sign_in(held).expect("stored");
}

#[test]
fn a_sign_out_clears_it() {
    run_paused(async {
        let (rig, mut script) = scripted();
        sign_in_as(&rig, BOB);
        let token = challenge_token("one");
        answered(&rig, &mut script, (201, mfa(&token))).await;
        assert_eq!(rig.auth.challenge(), pending(&token));
        // The challenge did not end the session of the user who was signed in.
        assert_eq!(rig.user().as_deref(), Some(BOB));
        rig.session.detach();
        // The task that follows the session wipes it, not the read.
        settle().await;
        let held = format!("{:?}", rig.auth);
        assert!(held.contains("held: Mutex { data: None"), "{held}");
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn a_sign_out_of_a_guest_ends_it_too() {
    run_paused(async {
        // The auth state does not change, so nothing announces it: the read sees it.
        let (rig, _script) = challenged(&challenge_token("one")).await;
        rig.session.detach();
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn it_is_not_handed_out_under_another_session() {
    run_paused(async {
        let (rig, _script) = challenged(&challenge_token("one")).await;
        sign_in_as(&rig, BOB);
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn it_is_over_when_the_time_of_the_token_is() {
    run_paused(async {
        let token = challenge_token("one");
        let (rig, _script) = challenged(&token).await;
        tokio::time::sleep(Duration::from_secs(290)).await;
        assert_eq!(rig.auth.challenge(), pending(&token));
        tokio::time::sleep(Duration::from_secs(11)).await;
        assert_eq!(rig.auth.challenge(), Challenge::Expired);
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn a_token_that_does_not_say_its_time_is_kept() {
    run_paused(async {
        let (rig, _script) = challenged("opaque").await;
        tokio::time::sleep(Duration::from_secs(3600)).await;
        assert_eq!(rig.auth.challenge(), pending("opaque"));
        rig.auth.clear_challenge();
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}
