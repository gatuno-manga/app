//! A server that is slow, or that never answers: how long a submit waits and what it then says.

use std::time::Duration;

use gatuno_authentication::Challenge;
use gatuno_authentication::domain::{
    Activity, Failure, SignInOutcome, SignInState, SignUpOutcome, SignUpState,
};
use gatuno_http::{TransportFailure, endpoint};
use gatuno_testkit::HttpMock;
use serde_json::json;
use tokio::time::sleep;

use crate::common::{
    ADA, Asked, Rig, Script, challenge_token, created, mfa, mount, pending, refusal, run,
    run_paused, scripted, settle, sign_in_end, sign_in_input, sign_up_end, sign_up_input, tokens,
};

/// The longest an answer may take: a request has 5 s to go out and 20 s to be answered.
const JUST_IN_TIME: Duration = Duration::from_millis(24_900);
/// The wait has run out.
const TOO_LATE: Duration = Duration::from_millis(25_100);

/// The next request, `wait` after it was sent.
async fn asked_after(script: &mut Script, wait: Duration) -> Asked {
    let asked = script.next().await;
    sleep(wait).await;
    asked
}

#[test]
fn a_slow_sign_in_is_waited_for() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        screen.submit(sign_in_input());
        let asked = asked_after(&mut script, JUST_IN_TIME).await;
        assert_eq!(screen.state(), SignInState::busy());
        asked.reply(201, &tokens(ADA));
        assert_eq!(sign_in_end(&screen).await, SignInOutcome::SignedIn);
        assert_eq!(rig.user().as_deref(), Some(ADA));
    });
}

#[test]
fn a_slow_answer_that_asks_for_a_second_factor_holds_the_challenge() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        screen.submit(sign_in_input());
        let asked = asked_after(&mut script, JUST_IN_TIME).await;
        let token = challenge_token("slow");
        asked.reply(201, &mfa(&token));
        assert_eq!(sign_in_end(&screen).await, SignInOutcome::MfaRequired);
        assert_eq!(rig.auth.challenge(), pending(&token));
    });
}

#[test]
fn a_sign_in_with_no_answer_says_so_and_can_be_sent_again() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_in();
        screen.submit(sign_in_input());
        let late = asked_after(&mut script, TOO_LATE).await;
        let wanted = SignInState::ended(SignInOutcome::Failed(Failure::NoAnswer));
        assert_eq!(screen.state(), wanted);
        // An answer that comes after the wait changes nothing.
        late.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state(), wanted);
        rig.assert_untouched();
        screen.submit(sign_in_input());
        script.next().await.reply(201, &tokens(ADA));
        assert_eq!(sign_in_end(&screen).await, SignInOutcome::SignedIn);
    });
}

#[test]
fn each_request_of_a_slow_sign_up_is_waited_for() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_up();
        screen.submit(sign_up_input());
        let creation = asked_after(&mut script, JUST_IN_TIME).await;
        creation.reply(201, &tokens(ADA));
        let sign_in = asked_after(&mut script, JUST_IN_TIME).await;
        assert_eq!(sign_in.request.url.path(), endpoint::SIGN_IN);
        assert_eq!(screen.state(), SignUpState::busy());
        sign_in.reply(201, &tokens(ADA));
        assert_eq!(sign_up_end(&screen).await, SignUpOutcome::SignedIn);
    });
}

#[test]
fn a_creation_with_no_answer_is_unconfirmed_and_does_not_sign_in() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_up();
        screen.submit(sign_up_input());
        let late = asked_after(&mut script, TOO_LATE).await;
        let wanted = SignUpState::ended(SignUpOutcome::Unconfirmed);
        assert_eq!(screen.state(), wanted);
        late.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state(), wanted);
        script.assert_quiet();
        rig.assert_untouched();
        // The form can be sent again; the server says when the email is taken.
        screen.submit(sign_up_input());
        script.next().await.reply(400, &json!({}));
        let refused = SignUpOutcome::Failed(Failure::Rejected);
        assert_eq!(sign_up_end(&screen).await, refused);
    });
}

#[test]
fn a_sign_in_after_the_creation_with_no_answer_ends_too() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_sign_up();
        screen.submit(sign_up_input());
        script.next().await.reply(201, &tokens(ADA));
        let _unanswered = asked_after(&mut script, TOO_LATE).await;
        let wanted = SignUpOutcome::AccountCreated(Failure::NoAnswer);
        assert_eq!(screen.state(), SignUpState::ended(wanted));
        rig.assert_untouched();
    });
}

async fn unanswered_creation(failure: TransportFailure) -> SignUpOutcome {
    let (rig, mut script) = scripted();
    let screen = rig.auth.open_sign_up();
    screen.submit(sign_up_input());
    script.next().await.fail(failure);
    let outcome = sign_up_end(&screen).await;
    script.assert_quiet();
    outcome
}

#[test]
fn only_a_creation_that_went_out_is_unconfirmed() {
    let offline = SignUpOutcome::Failed(Failure::Offline);
    let cases = [
        (TransportFailure::Transient, SignUpOutcome::Unconfirmed),
        // The connection never opened, so there is no account.
        (TransportFailure::Offline, offline),
    ];
    for (failure, wanted) in cases {
        assert_eq!(run_paused(unanswered_creation(failure)), wanted);
    }
}

async fn creation_answered(status: u16) -> SignUpOutcome {
    let api = HttpMock::start().await;
    mount(&api, endpoint::SIGN_UP, refusal(status, "x")).await;
    mount(&api, endpoint::SIGN_IN, created(&tokens(ADA))).await;
    let rig = Rig::at(&api);
    let screen = rig.auth.open_sign_up();
    screen.submit(sign_up_input());
    let outcome = sign_up_end(&screen).await;
    assert_eq!(api.request_count(endpoint::SIGN_IN).await, 0);
    outcome
}

#[test]
fn a_gateway_that_gave_up_leaves_the_creation_unconfirmed() {
    for status in [502, 504] {
        assert_eq!(run(creation_answered(status)), SignUpOutcome::Unconfirmed);
    }
}

#[test]
fn a_close_during_a_long_wait_drops_the_answer() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let (sign_in, sign_up) = (rig.auth.open_sign_in(), rig.auth.open_sign_up());
        sign_in.submit(sign_in_input());
        let first = asked_after(&mut script, Duration::from_secs(8)).await;
        sign_up.submit(sign_up_input());
        let second = asked_after(&mut script, Duration::from_secs(8)).await;
        sign_in.close();
        sign_up.close();
        first.reply(201, &tokens(ADA));
        second.reply(201, &tokens(ADA));
        sleep(TOO_LATE).await;
        // No outcome, no sign-in after the creation, nobody signed in.
        assert_eq!(sign_in.state().outcome, None);
        assert_eq!(sign_up.state().outcome, None);
        assert_eq!(sign_up.state().activity, Activity::Busy);
        script.assert_quiet();
        rig.assert_untouched();
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}
