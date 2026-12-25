//! Submits and answers that cross: a double submit, a close, a sign-out and another sign-in.

use gatuno_authentication::Challenge;
use gatuno_authentication::domain::{Activity, Failure, SignInOutcome, SignInState, SignUpOutcome};
use gatuno_http::endpoint;
use serde_json::{Value, json};

use crate::common::{
    ADA, BOB, challenge_token, mfa, pending, run_paused, scripted, settle, sign_in_end,
    sign_in_input, sign_up_end, sign_up_input, tokens,
};

const SUPERSEDED: SignInOutcome = SignInOutcome::Failed(Failure::Superseded);

#[test]
fn a_double_submit_sends_one_request() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        screen.submit(sign_in_input());
        screen.submit(sign_in_input());
        let asked = script.next().await;
        screen.submit(sign_in_input());
        settle().await;
        script.assert_quiet();
        assert_eq!(screen.state(), SignInState::busy());
        asked.reply(401, &json!({}));
        let wanted = SignInOutcome::Failed(Failure::InvalidCredentials);
        assert_eq!(sign_in_end(&screen).await, wanted);
        // The form can be sent again.
        screen.submit(sign_in_input());
        script.next().await.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state().outcome, Some(SignInOutcome::SignedIn));
    });
}

#[test]
fn a_form_with_an_error_does_not_end_a_running_submit() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        screen.submit(sign_in_input());
        screen.submit(gatuno_authentication::domain::SignInInput {
            email: String::new(),
            password: String::new(),
        });
        assert_eq!(screen.state(), SignInState::busy());
        script.next().await.reply(201, &tokens(ADA));
        assert_eq!(sign_in_end(&screen).await, SignInOutcome::SignedIn);
    });
}

async fn closed_before(body: Value) {
    let (rig, mut script) = scripted();
    let screen = rig.auth.open_sign_in();
    screen.submit(sign_in_input());
    let asked = script.next().await;
    screen.close();
    asked.reply(201, &body);
    settle().await;
    rig.assert_untouched();
    assert_eq!(rig.auth.challenge(), Challenge::Missing);
    assert_eq!(screen.state(), SignInState::busy());
    screen.submit(sign_in_input());
    settle().await;
    script.assert_quiet();
}

#[test]
fn an_answer_after_the_close_is_dropped() {
    for body in [tokens(ADA), mfa(&challenge_token("late"))] {
        run_paused(closed_before(body));
    }
}

#[test]
fn a_dropped_screen_is_closed() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_up();
        screen.submit(sign_up_input());
        let asked = script.next().await;
        drop(screen);
        asked.reply(201, &tokens(ADA));
        settle().await;
        // The account may exist, but nobody asked for its sign-in any more.
        script.assert_quiet();
        rig.assert_untouched();
    });
}

async fn signed_out_before(body: Value) {
    let (rig, mut script) = scripted();
    let screen = rig.auth.open_sign_in();
    screen.submit(sign_in_input());
    let asked = script.next().await;
    rig.session.detach();
    asked.reply(201, &body);
    assert_eq!(sign_in_end(&screen).await, SUPERSEDED);
    rig.assert_untouched();
    assert_eq!(rig.auth.challenge(), Challenge::Missing);
}

#[test]
fn an_answer_after_a_sign_out_is_dropped() {
    for body in [tokens(ADA), mfa(&challenge_token("late"))] {
        run_paused(signed_out_before(body));
    }
}

#[test]
fn a_sign_out_between_the_creation_and_the_sign_in_drops_the_sign_in() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_up();
        screen.submit(sign_up_input());
        script.next().await.reply(201, &tokens(ADA));
        let asked = script.next().await;
        assert_eq!(asked.request.url.path(), endpoint::SIGN_IN);
        rig.session.detach();
        asked.reply(201, &tokens(ADA));
        let wanted = SignUpOutcome::AccountCreated(Failure::Superseded);
        assert_eq!(sign_up_end(&screen).await, wanted);
        rig.assert_untouched();
    });
}

#[test]
fn an_answer_after_another_sign_in_won_is_dropped() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let (first, second) = (rig.auth.open_sign_in(), rig.auth.open_sign_in());
        first.submit(sign_in_input());
        let late = script.next().await;
        second.submit(sign_in_input());
        script.next().await.reply(201, &tokens(BOB));
        assert_eq!(sign_in_end(&second).await, SignInOutcome::SignedIn);
        late.reply(201, &tokens(ADA));
        assert_eq!(sign_in_end(&first).await, SUPERSEDED);
        assert_eq!(rig.user().as_deref(), Some(BOB));
        assert_eq!(rig.session.saved_sign_ins().current(), 1);
    });
}

async fn late_after_a_challenge(status: u16, body: Value) {
    let (rig, mut script) = scripted();
    let (first, second) = (rig.auth.open_sign_in(), rig.auth.open_sign_in());
    first.submit(sign_in_input());
    let late = script.next().await;
    second.submit(sign_in_input());
    let token = challenge_token("new");
    script.next().await.reply(201, &mfa(&token));
    assert_eq!(sign_in_end(&second).await, SignInOutcome::MfaRequired);
    late.reply(status, &body);
    assert_eq!(sign_in_end(&first).await, SUPERSEDED);
    assert_eq!(rig.auth.challenge(), pending(&token));
    rig.assert_untouched();
}

#[test]
fn an_older_answer_does_not_touch_a_newer_challenge() {
    // The session is the same through all of it, so only the order of the attempts tells.
    let answers = [
        (401, json!({})),
        (201, tokens(ADA)),
        (201, mfa(&challenge_token("old"))),
    ];
    for (status, body) in answers {
        run_paused(late_after_a_challenge(status, body));
    }
}

#[test]
fn a_late_subscriber_sees_the_last_outcome() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        assert_eq!(screen.state(), SignInState::default());
        screen.submit(sign_in_input());
        assert_eq!(screen.watch().borrow().activity, Activity::Busy);
        script.next().await.reply(401, &json!({}));
        settle().await;
        let wanted = SignInOutcome::Failed(Failure::InvalidCredentials);
        assert_eq!(*screen.watch().borrow(), SignInState::ended(wanted));
    });
}
