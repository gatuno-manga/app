//! One test per way a sign-in can end.

use std::time::Duration;

use gatuno_authentication::Challenge;
use gatuno_authentication::domain::{Failure, SignInOutcome};
use gatuno_core::ErrorCode;
use gatuno_http::{TransportFailure, endpoint};
use gatuno_session::Owner;
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::{Value, json};

use crate::common::{
    ADA, EMAIL, PASSWORD, Rig, challenge_token, created, jwt, mfa, pending, refusal, run,
    run_paused, scripted, signing_in, tokens,
};

#[test]
fn a_sign_in_stores_the_tokens_and_changes_the_auth_state() {
    run(async {
        let api = signing_in(created(&tokens(ADA))).await;
        let rig = Rig::at(&api);
        assert_eq!(rig.sign_in().await, SignInOutcome::SignedIn);
        assert_eq!(rig.user().as_deref(), Some(ADA));
        assert_eq!(rig.saved(), 1);
        assert_eq!(rig.session.saved_sign_ins().current(), 1);
    });
}

#[test]
fn the_request_is_what_the_api_reads() {
    run(async {
        let api = signing_in(created(&tokens(ADA))).await;
        Rig::at(&api).sign_in().await;
        let sent = api.requests_without_probe().await;
        let request = sent.first().expect("request");
        let body: Value = request.body_json().expect("json");
        // `forbidNonWhitelisted`: a field more is a 400.
        assert_eq!(body, json!({"email": EMAIL, "password": PASSWORD}));
        assert_eq!(request.headers["content-type"], "application/json");
        // Without it the api takes the client for a browser and sends no refresh token.
        assert_eq!(request.headers["x-client-platform"], "mobile");
        // The api knows a device by it, and asks for the second factor on an unknown one.
        assert_eq!(request.headers["x-device-id"], "device-1");
        assert!(!request.headers.contains_key("authorization"));
        assert_eq!(sent.len(), 1);
    });
}

#[test]
fn an_mfa_answer_holds_the_challenge_and_stores_nothing() {
    run(async {
        let token = challenge_token("one");
        let api = signing_in(created(&mfa(&token))).await;
        let rig = Rig::at(&api);
        assert_eq!(rig.sign_in().await, SignInOutcome::MfaRequired);
        rig.assert_untouched();
        assert_eq!(rig.auth.challenge(), pending(&token));
        // It is read, not taken: a wrong code leaves it for the next one.
        assert_eq!(rig.auth.challenge(), pending(&token));
    });
}

fn failure_of(answer: ResponseTemplate) -> Failure {
    run(refused(answer))
}

async fn refused(answer: ResponseTemplate) -> Failure {
    let api = signing_in(answer).await;
    let rig = Rig::at(&api);
    let outcome = rig.sign_in().await;
    rig.assert_untouched();
    assert_eq!(rig.auth.challenge(), Challenge::Missing);
    let SignInOutcome::Failed(failure) = outcome else {
        panic!("{outcome:?}");
    };
    failure
}

#[test]
fn each_refusal_of_the_server_has_its_failure() {
    let limited = |wait| Failure::RateLimited { wait };
    let cases = [
        (401, Failure::InvalidCredentials),
        (400, Failure::Rejected),
        (403, Failure::Unexpected),
        (404, Failure::Unexpected),
        (429, limited(None)),
        (500, Failure::Failed(ErrorCode::ServerError)),
        (503, Failure::Failed(ErrorCode::ServerError)),
    ];
    for (status, wanted) in cases {
        let seen = failure_of(refusal(status, "User not exists"));
        assert_eq!(seen, wanted, "{status}");
    }
}

#[test]
fn a_rate_limit_says_how_long_to_wait() {
    // `short` is the throttler of the api on this route; a proxy sends the plain header.
    let named = refusal(429, "x").insert_header("Retry-After-short", "58");
    let plain = refusal(429, "x").insert_header("Retry-After", "7");
    let date = refusal(429, "x").insert_header("Retry-After", "Wed, 21 Oct 2026 07:28:00 GMT");
    let days = refusal(429, "x").insert_header("Retry-After", "864000");
    let waits = [
        (named, Some(58)),
        (plain, Some(7)),
        (date, None),
        (days, Some(3600)),
    ];
    for (answer, seconds) in waits {
        let wait = seconds.map(Duration::from_secs);
        assert_eq!(failure_of(answer), Failure::RateLimited { wait });
    }
}

#[test]
fn an_answer_that_is_not_the_apis_stores_nothing() {
    let nobody = jwt(&json!({"exp": 4_000_000_000_u32}));
    let bodies = [
        json!("<html>Sign in to the hotel</html>"),
        json!({}),
        // What a browser gets: no refresh token.
        json!({"accessToken": jwt(&json!({"sub": ADA, "roles": []})), "sessionId": "1"}),
        json!({"accessToken": "", "refreshToken": ""}),
        json!({"accessToken": nobody, "refreshToken": "r", "sessionId": "1"}),
        json!({"mfaRequired": true, "mfaType": "totp"}),
        mfa(""),
    ];
    for body in bodies {
        assert_eq!(failure_of(created(&body)), Failure::Unexpected);
    }
}

#[test]
fn the_password_does_not_follow_a_redirect_to_another_host() {
    run(async {
        let other = signing_in(created(&tokens(ADA))).await;
        let elsewhere = format!("{}{}", other.uri(), endpoint::SIGN_IN);
        let redirect = ResponseTemplate::new(307).insert_header("location", elsewhere.as_str());
        assert_eq!(refused(redirect).await, Failure::Unexpected);
        assert_eq!(other.requests_without_probe().await.len(), 0);
    });
}

async fn unanswered(failure: TransportFailure) -> SignInOutcome {
    let (rig, mut script) = scripted();
    let failing = async { script.next().await.fail(failure) };
    let (outcome, ()) = tokio::join!(rig.sign_in(), failing);
    rig.assert_untouched();
    outcome
}

#[test]
fn a_failure_with_no_answer_is_told_apart() {
    let transient = Failure::Failed(ErrorCode::Transient);
    let cases = [
        (TransportFailure::Offline, Failure::Offline),
        (TransportFailure::Transient, transient),
        (TransportFailure::Tls, Failure::Failed(ErrorCode::Tls)),
    ];
    for (failure, wanted) in cases {
        let outcome = run_paused(unanswered(failure));
        assert_eq!(outcome, SignInOutcome::Failed(wanted));
    }
}

#[test]
fn a_server_that_never_answers_ends_the_submit() {
    run_paused(async {
        let (rig, _script) = scripted();
        let wanted = Failure::Failed(ErrorCode::Transient);
        let screen = rig.auth.open_sign_in();
        screen.submit(crate::common::sign_in_input());
        tokio::time::sleep(Duration::from_secs(31)).await;
        assert_eq!(screen.state().outcome, Some(SignInOutcome::Failed(wanted)));
    });
}

#[test]
fn a_store_that_lost_its_key_signs_nobody_in_and_the_next_try_does() {
    run(async {
        let api = signing_in(created(&tokens(ADA))).await;
        let rig = Rig::at(&api);
        rig.secrets.invalidate(Owner::Session);
        let wanted = SignInOutcome::Failed(Failure::NotStored);
        assert_eq!(rig.sign_in().await, wanted);
        rig.assert_untouched();
        assert_eq!(rig.sign_in().await, SignInOutcome::SignedIn);
        assert_eq!(rig.saved(), 1);
    });
}

#[test]
fn a_store_that_cannot_write_now_still_signs_in() {
    run(async {
        let api: HttpMock = signing_in(created(&tokens(ADA))).await;
        let rig = Rig::at(&api);
        rig.secrets.fail_next_writes(Owner::Session, 1);
        assert_eq!(rig.sign_in().await, SignInOutcome::SignedIn);
        assert_eq!(rig.user().as_deref(), Some(ADA));
        // Not saved yet, so not counted: the sign-out marker of `app` must not be reset.
        assert_eq!(rig.session.saved_sign_ins().current(), 0);
    });
}
