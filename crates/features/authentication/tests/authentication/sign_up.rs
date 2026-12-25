//! Sign-up: the account, then the sign-in with the same values (`AUTH-C3`).

use std::time::Duration;

use gatuno_authentication::domain::{Failure, SignUpOutcome};
use gatuno_http::endpoint;
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::{Value, json};

use crate::common::{
    ADA, BOB, EMAIL, PASSWORD, Rig, challenge_token, created, mfa, mount, pending, refusal, run,
    sign_up_end, sign_up_input, tokens,
};

async fn server(sign_up: ResponseTemplate, sign_in: ResponseTemplate) -> HttpMock {
    let api = HttpMock::start().await;
    mount(&api, endpoint::SIGN_UP, sign_up).await;
    mount(&api, endpoint::SIGN_IN, sign_in).await;
    api
}

async fn signed_up(rig: &Rig) -> SignUpOutcome {
    let screen = rig.auth.open_sign_up();
    screen.submit(sign_up_input());
    sign_up_end(&screen).await
}

#[test]
fn a_sign_up_signs_in_with_the_same_values() {
    run(async {
        // The tokens of the creation itself are not used: the ones of the sign-in are.
        let api = server(created(&tokens(BOB)), created(&tokens(ADA))).await;
        let rig = Rig::at(&api);
        assert_eq!(signed_up(&rig).await, SignUpOutcome::SignedIn);
        assert_eq!(rig.user().as_deref(), Some(ADA));
        assert_eq!(rig.session.saved_sign_ins().current(), 1);
        let sent = api.requests_without_probe().await;
        let routes: Vec<&str> = sent.iter().map(|request| request.url.path()).collect();
        assert_eq!(routes, [endpoint::SIGN_UP, endpoint::SIGN_IN]);
        // The confirmation is not sent: the api refuses a field it does not know.
        let wanted = json!({"email": EMAIL, "password": PASSWORD});
        let bodies: Vec<Value> = sent
            .iter()
            .filter_map(|sent| sent.body_json().ok())
            .collect();
        assert_eq!(bodies, [wanted.clone(), wanted]);
    });
}

async fn refused_creation(answer: ResponseTemplate, failure: Failure) {
    let api = server(answer, created(&tokens(ADA))).await;
    let rig = Rig::at(&api);
    assert_eq!(signed_up(&rig).await, SignUpOutcome::Failed(failure));
    assert_eq!(api.request_count(endpoint::SIGN_IN).await, 0);
    rig.assert_untouched();
}

#[test]
fn a_refused_creation_does_not_sign_in() {
    let taken = refusal(400, "User already exists");
    let limited = refusal(429, "x").insert_header("Retry-After-short", "9");
    let wait = Some(Duration::from_secs(9));
    let cases = [
        (taken, Failure::Rejected),
        (limited, Failure::RateLimited { wait }),
        // Only a sign-in can have wrong credentials.
        (refusal(401, "Failed to create user"), Failure::Unexpected),
        // A 200 that is not the api's, as the page of a captive portal, created nothing.
        (
            ResponseTemplate::new(200).set_body_string("<html>Hotel</html>"),
            Failure::Unexpected,
        ),
        (created(&json!({})), Failure::Unexpected),
    ];
    for (answer, failure) in cases {
        run(refused_creation(answer, failure));
    }
}

#[test]
fn a_failed_sign_in_after_the_creation_says_the_account_exists() {
    run(async {
        let api = server(created(&tokens(ADA)), refusal(429, "x")).await;
        let rig = Rig::at(&api);
        let failure = Failure::RateLimited { wait: None };
        let wanted = SignUpOutcome::AccountCreated(failure);
        assert_eq!(signed_up(&rig).await, wanted);
        rig.assert_untouched();
    });
}

#[test]
fn a_sign_up_that_needs_a_second_factor_holds_the_challenge() {
    run(async {
        let token = challenge_token("new");
        let api = server(created(&tokens(ADA)), created(&mfa(&token))).await;
        let rig = Rig::at(&api);
        assert_eq!(signed_up(&rig).await, SignUpOutcome::MfaRequired);
        assert_eq!(rig.auth.challenge(), pending(&token));
        rig.assert_untouched();
    });
}
