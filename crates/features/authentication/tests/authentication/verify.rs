//! The challenge screen: how a verify ends, and the notice of an expired challenge.

use std::time::Duration;

use gatuno_authentication::domain::{
    ChallengeFailure, ChallengeOutcome, ChallengeState, CodeError, Failure, Notice, SignInOutcome,
};
use gatuno_authentication::{Challenge, MfaChallenge};
use gatuno_core::ErrorCode;
use gatuno_http::{TransportFailure, endpoint};
use gatuno_session::Owner;
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::{Value, json};

use crate::common::{
    ADA, Rig, Script, answered, challenge_token, challenged, created, mfa, mount, pending, refusal,
    refused, run, run_paused, scripted, settle, sign_in_as, signing_in, tokens,
};

const CODE: &str = "123456";
const SIGNED_IN: ChallengeOutcome = ChallengeOutcome::SignedIn;
const NO_CHALLENGE: ChallengeOutcome = ChallengeOutcome::Failed(ChallengeFailure::NoChallenge);
const EXPIRED: ChallengeOutcome = ChallengeOutcome::Failed(ChallengeFailure::Expired);
const WRONG: ChallengeOutcome = ChallengeOutcome::Failed(ChallengeFailure::WrongCode);

const fn other(failure: Failure) -> ChallengeOutcome {
    ChallengeOutcome::Failed(ChallengeFailure::Other(failure))
}

async fn end_of(screen: &MfaChallenge) -> ChallengeOutcome {
    let mut state = screen.watch();
    let ended = state.wait_for(|state| state.outcome.is_some());
    let limit = Duration::from_secs(60);
    let state = tokio::time::timeout(limit, ended).await;
    let state = *state.expect("in time").expect("open");
    state.outcome.expect("outcome")
}

/// Verifies [`CODE`] on `screen` with the server answering `status` and `body`.
async fn verified(
    screen: &MfaChallenge,
    script: &mut Script,
    (status, body): (u16, Value),
) -> ChallengeOutcome {
    screen.verify(CODE.to_owned());
    script.next().await.reply(status, &body);
    settle().await;
    end_of(screen).await
}

/// A rig over a server that asks for a second factor, signed in up to the challenge.
async fn challenged_at(answer: ResponseTemplate) -> (Rig, gatuno_testkit::HttpMock) {
    let api = signing_in(created(&mfa(&challenge_token("one")))).await;
    mount(&api, endpoint::MFA_VERIFY_LOGIN, answer).await;
    let rig = Rig::at(&api);
    assert_eq!(rig.sign_in().await, SignInOutcome::MfaRequired);
    (rig, api)
}

#[test]
fn a_right_code_signs_in_as_a_sign_in_does() {
    run(async {
        let (rig, _api) = challenged_at(created(&tokens(ADA))).await;
        let screen = rig.auth.open_mfa_challenge();
        assert_eq!(screen.state(), ChallengeState::default());
        screen.verify(CODE.to_owned());
        assert_eq!(end_of(&screen).await, SIGNED_IN);
        assert_eq!(rig.user().as_deref(), Some(ADA));
        assert_eq!(rig.saved(), 1);
        assert_eq!(rig.session.saved_sign_ins().current(), 1);
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
        // Another verify does not cover the success: a slow listener must still see it.
        screen.verify(CODE.to_owned());
        assert_eq!(screen.state(), ChallengeState::ended(SIGNED_IN));
    });
}

#[test]
fn the_request_is_what_the_api_reads() {
    run(async {
        let (rig, api) = challenged_at(created(&tokens(ADA))).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify("  ab12c-DE345 \n".to_owned());
        end_of(&screen).await;
        let sent = api.requests_to(endpoint::MFA_VERIFY_LOGIN).await;
        assert_eq!(sent.len(), 1);
        let body: Value = sent[0].body_json().expect("json");
        // `forbidNonWhitelisted`: a field more is a 400.
        let wanted = json!({"mfaToken": challenge_token("one"), "code": "ab12c-DE345"});
        assert_eq!(body, wanted);
        // Without it the api sends no refresh token.
        assert_eq!(sent[0].headers["x-client-platform"], "mobile");
        assert!(!sent[0].headers.contains_key("authorization"));
    });
}

#[test]
fn the_token_does_not_follow_a_redirect_to_another_host() {
    run(async {
        let elsewhere = signing_in(created(&tokens(ADA))).await;
        let target = format!("{}{}", elsewhere.uri(), endpoint::MFA_VERIFY_LOGIN);
        let redirect = ResponseTemplate::new(307).insert_header("location", target.as_str());
        let (rig, _api) = challenged_at(redirect).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        assert_eq!(end_of(&screen).await, other(Failure::Unexpected));
        assert_eq!(elsewhere.requests_without_probe().await.len(), 0);
        rig.assert_untouched();
    });
}

#[test]
fn with_no_challenge_the_first_state_says_so_and_nothing_is_sent() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let screen = rig.auth.open_mfa_challenge();
        assert_eq!(screen.state(), ChallengeState::ended(NO_CHALLENGE));
        screen.verify(CODE.to_owned());
        screen.verify(String::new());
        settle().await;
        assert_eq!(screen.state(), ChallengeState::ended(NO_CHALLENGE));
        script.assert_quiet();
    });
}

#[test]
fn a_challenge_cleared_meanwhile_is_no_challenge_and_nothing_is_sent() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        rig.auth.clear_challenge();
        screen.verify(CODE.to_owned());
        assert_eq!(end_of(&screen).await, NO_CHALLENGE);
        script.assert_quiet();
    });
}

fn typed(screen: &MfaChallenge, code: &str) -> ChallengeState {
    screen.verify(code.to_owned());
    screen.state()
}

#[test]
fn a_code_no_api_takes_is_a_field_error_and_is_not_sent() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        let long = "1".repeat(65);
        let cases = [
            ("", CodeError::Missing),
            (" \t", CodeError::Missing),
            (" 12345 ", CodeError::Malformed),
            (long.as_str(), CodeError::Malformed),
        ];
        let seen = cases.map(|(code, _)| typed(&screen, code));
        assert_eq!(seen, cases.map(|(_, error)| ChallengeState::invalid(error)));
        settle().await;
        script.assert_quiet();
        // The longest code the api takes goes out.
        screen.verify("1".repeat(64));
        script.next().await;
    });
}

async fn refused_with(answer: (u16, Value)) -> ChallengeOutcome {
    let token = challenge_token("one");
    let (rig, mut script) = challenged(&token).await;
    let screen = rig.auth.open_mfa_challenge();
    let outcome = verified(&screen, &mut script, answer).await;
    rig.assert_untouched();
    let expired = outcome == EXPIRED;
    let held = if expired {
        Challenge::Missing
    } else {
        pending(&token)
    };
    assert_eq!(rig.auth.challenge(), held);
    let told = rig.auth.open_sign_in().take_notice();
    assert_eq!(told, expired.then_some(Notice::ChallengeExpired));
    outcome
}

fn assert_refusals<const COUNT: usize>(cases: [((u16, Value), ChallengeOutcome); COUNT]) {
    for (answer, wanted) in cases {
        let said = format!("{answer:?}");
        assert_eq!(run_paused(refused_with(answer)), wanted, "{said}");
    }
}

#[test]
fn a_401_is_a_wrong_code_or_an_expired_challenge_by_what_it_says() {
    assert_refusals([
        (refused(401, "Invalid MFA code"), WRONG),
        (refused(401, "Invalid MFA challenge token"), EXPIRED),
        (refused(401, "Invalid MFA challenge token purpose"), EXPIRED),
        (refused(401, "User not found"), EXPIRED),
    ]);
}

#[test]
fn each_other_refusal_of_the_server_has_its_failure() {
    let list = json!({"message": ["code must be longer"], "error": "x", "statusCode": 400});
    let portal = json!("Sign in to the hotel");
    let server = Failure::Failed(ErrorCode::ServerError);
    assert_refusals([
        ((400, list), WRONG),
        (
            refused(400, "User has no roles assigned"),
            other(Failure::Rejected),
        ),
        (
            refused(429, "x"),
            other(Failure::RateLimited { wait: None }),
        ),
        (refused(500, "x"), other(server)),
        (refused(504, "x"), other(Failure::NoAnswer)),
        // A 401 that is not about the code or the challenge.
        (refused(401, "Something new"), other(Failure::Unexpected)),
        // Not the api: a portal in between.
        ((401, portal.clone()), other(Failure::Unexpected)),
        ((201, portal), other(Failure::Unexpected)),
        ((201, mfa("again")), other(Failure::Unexpected)),
    ]);
}

#[test]
fn a_wrong_code_leaves_the_challenge_for_the_next_one() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        let wrong = refused(401, "Invalid MFA code");
        assert_eq!(verified(&screen, &mut script, wrong).await, WRONG);
        let right = (201, tokens(ADA));
        assert_eq!(verified(&screen, &mut script, right).await, SIGNED_IN);
    });
}

async fn unanswered(failure: TransportFailure) -> ChallengeOutcome {
    let token = challenge_token("one");
    let (rig, mut script) = challenged(&token).await;
    let screen = rig.auth.open_mfa_challenge();
    screen.verify(CODE.to_owned());
    script.next().await.fail(failure);
    let outcome = end_of(&screen).await;
    // The code may be used up at the server, so it is never sent again by itself.
    settle().await;
    script.assert_quiet();
    rig.assert_untouched();
    assert_eq!(rig.auth.challenge(), pending(&token));
    let right = (201, tokens(ADA));
    assert_eq!(verified(&screen, &mut script, right).await, SIGNED_IN);
    outcome
}

#[test]
fn a_verify_with_no_answer_is_told_apart_and_another_code_can_follow() {
    let cases = [
        (TransportFailure::Offline, Failure::Offline),
        (TransportFailure::Transient, Failure::NoAnswer),
        (TransportFailure::Tls, Failure::Failed(ErrorCode::Tls)),
    ];
    for (failure, wanted) in cases {
        assert_eq!(run_paused(unanswered(failure)), other(wanted));
    }
}

#[test]
fn a_slow_answer_is_waited_for_and_one_that_is_too_late_is_dropped() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        let asked = script.next().await;
        tokio::time::sleep(Duration::from_millis(24_900)).await;
        assert_eq!(screen.state(), ChallengeState::busy());
        tokio::time::sleep(Duration::from_millis(200)).await;
        asked.reply(201, &tokens(ADA));
        settle().await;
        assert_eq!(screen.state().outcome, Some(other(Failure::NoAnswer)));
        rig.assert_untouched();
    });
}

#[test]
fn a_store_that_lost_its_key_signs_nobody_in() {
    run(async {
        let (rig, _api) = challenged_at(created(&tokens(ADA))).await;
        rig.secrets.invalidate(Owner::Session);
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        assert_eq!(end_of(&screen).await, other(Failure::NotStored));
        rig.assert_untouched();
        // The session is another one now, so the challenge is gone.
        screen.verify(CODE.to_owned());
        let gone = ChallengeState::ended(NO_CHALLENGE);
        let mut state = screen.watch();
        state
            .wait_for(|state| *state == gone)
            .await
            .map(drop)
            .expect("open");
    });
}

#[test]
fn the_notice_of_an_expired_challenge_is_taken_once() {
    run(async {
        let answer = refusal(401, "Invalid MFA challenge token");
        let (rig, _api) = challenged_at(answer).await;
        let sign_in = rig.auth.open_sign_in();
        let screen = rig.auth.open_mfa_challenge();
        screen.verify(CODE.to_owned());
        assert_eq!(end_of(&screen).await, EXPIRED);
        // The challenge screen is gone before sign-in is shown.
        screen.close();
        drop(screen);
        assert_eq!(sign_in.take_notice(), Some(Notice::ChallengeExpired));
        assert_eq!(sign_in.take_notice(), None);
        assert_eq!(rig.auth.open_sign_in().take_notice(), None);
    });
}

#[test]
fn a_challenge_whose_time_is_over_is_not_sent() {
    run_paused(async {
        let (rig, mut script) = challenged(&challenge_token("one")).await;
        let screen = rig.auth.open_mfa_challenge();
        tokio::time::sleep(Duration::from_secs(301)).await;
        screen.verify(CODE.to_owned());
        assert_eq!(end_of(&screen).await, EXPIRED);
        script.assert_quiet();
        // What ended stays: the screen has asked for back once.
        screen.verify(CODE.to_owned());
        assert_eq!(screen.state(), ChallengeState::ended(EXPIRED));
        assert!(rig.auth.open_sign_in().take_notice().is_some());
    });
}

#[test]
fn a_screen_opened_after_the_time_is_expired_from_the_start() {
    run_paused(async {
        let (rig, _script) = challenged(&challenge_token("one")).await;
        tokio::time::sleep(Duration::from_secs(301)).await;
        let screen = rig.auth.open_mfa_challenge();
        assert_eq!(screen.state(), ChallengeState::ended(EXPIRED));
        assert!(rig.auth.open_sign_in().take_notice().is_some());
        assert_eq!(rig.auth.challenge(), Challenge::Missing);
    });
}

#[test]
fn a_sign_out_clears_the_notice() {
    run_paused(async {
        let (rig, mut script) = scripted();
        sign_in_as(&rig, ADA);
        let challenge = (201, mfa(&challenge_token("one")));
        answered(&rig, &mut script, challenge).await;
        let screen = rig.auth.open_mfa_challenge();
        let expired = refused(401, "Invalid MFA challenge token");
        assert_eq!(verified(&screen, &mut script, expired).await, EXPIRED);
        rig.session.detach();
        settle().await;
        assert_eq!(rig.auth.open_sign_in().take_notice(), None);
    });
}

/// A rig with the notice set and not taken.
async fn noticed() -> (Rig, Script) {
    let (rig, mut script) = challenged(&challenge_token("one")).await;
    let screen = rig.auth.open_mfa_challenge();
    let expired = refused(401, "Invalid MFA challenge token");
    assert_eq!(verified(&screen, &mut script, expired).await, EXPIRED);
    (rig, script)
}

#[test]
fn a_later_challenge_and_a_later_sign_in_clear_the_notice() {
    for answer in [(201, mfa(&challenge_token("two"))), (201, tokens(ADA))] {
        run_paused(noticed_then(answer));
    }
}

async fn noticed_then(answer: (u16, Value)) {
    let (rig, mut script) = noticed().await;
    answered(&rig, &mut script, answer).await;
    assert_eq!(rig.auth.open_sign_in().take_notice(), None);
}
