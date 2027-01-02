//! The MFA settings page: each use case and how it fails.

use std::time::Duration;

use gatuno_authentication::MfaSettings;
use gatuno_authentication::domain::{
    CodeError, Confirmation, Failure, MfaActivity, MfaFailure, MfaPhase, MfaSettingsState,
    TotpStatus,
};
use gatuno_core::ErrorCode;
use gatuno_http::{TransportFailure, endpoint};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, Request, ResponseTemplate};
use serde_json::{Value, json};

use crate::common::{
    ADA, DISABLED, ENABLED, Rig, SECRET, Script, codes, created, key, link, mount, page, refused,
    reply, run, run_paused, scripted, setting_up, settle, sign_in_as, sign_in_to, status,
};

const CODE: &str = "123456";
const FACTOR_ON: MfaPhase = MfaPhase::Status(ENABLED);
const FACTOR_OFF: MfaPhase = MfaPhase::Status(DISABLED);

const fn shows(phase: MfaPhase) -> MfaSettingsState {
    MfaSettingsState::at(phase)
}

const fn other(failure: Failure) -> MfaFailure {
    MfaFailure::Other(failure)
}

fn assert_nothing_shown(page: &MfaSettings) {
    assert_eq!(page.setup_secret(), None);
    assert_eq!(page.authenticator_link(), None);
    assert!(page.backup_codes().is_empty());
}

async fn until(page: &MfaSettings, phase: MfaPhase) {
    let mut state = page.watch();
    let there = state.wait_for(|state| *state == shows(phase));
    let there = tokio::time::timeout(Duration::from_secs(10), there).await;
    there.expect("in time").map(drop).expect("open");
}

async fn serve() -> HttpMock {
    let api = HttpMock::start().await;
    let read = Mock::given(method("GET")).and(path(endpoint::MFA_STATUS));
    let answer = ResponseTemplate::new(200).set_body_json(status(&ENABLED));
    read.respond_with(answer).mount(api.server()).await;
    mount(&api, endpoint::MFA_TOTP_SETUP, created(&key())).await;
    mount(&api, endpoint::MFA_TOTP_VERIFY_SETUP, created(&codes())).await;
    let off = created(&json!({"enabled": false}));
    mount(&api, endpoint::MFA_TOTP_DISABLE, off).await;
    api
}

#[test]
fn a_set_up_shows_the_secret_then_the_codes_and_then_the_status() {
    run(async {
        let api = serve().await;
        let rig = Rig::at(&api);
        sign_in_to(&rig, ADA, &api.uri());
        let page = rig.auth.open_mfa_settings();
        until(&page, FACTOR_ON).await;
        page.reconfigure(format!(" {CODE} "));
        until(&page, MfaPhase::Setup).await;
        assert_eq!(page.setup_secret().as_deref(), Some(SECRET));
        assert_eq!(page.authenticator_link(), Some(link()));
        assert!(page.backup_codes().is_empty());
        page.confirm_setup(format!(" {CODE} "));
        until(&page, MfaPhase::BackupCodes).await;
        assert_eq!(page.setup_secret(), None);
        assert_eq!(page.authenticator_link(), None);
        assert_eq!(page.backup_codes(), ["0A1B2-C3D4E", "5F607-18293"]);
        page.codes_saved();
        assert_nothing_shown(&page);
        until(&page, FACTOR_ON).await;
        page.disable("0A1B2-C3D4E".to_owned());
        until(&page, FACTOR_OFF).await;
        assert_requests(&api).await;
    });
}

async fn assert_requests(api: &HttpMock) {
    let bodies = [
        (endpoint::MFA_TOTP_VERIFY_SETUP, vec![CODE]),
        (endpoint::MFA_TOTP_DISABLE, vec![CODE, "0A1B2-C3D4E"]),
    ];
    for (route, codes) in bodies {
        let sent = api.requests_to(route).await;
        let bodies: Vec<Value> = sent.iter().flat_map(Request::body_json).collect();
        let wanted: Vec<Value> = codes.iter().map(|code| json!({"code": code})).collect();
        assert_eq!(bodies, wanted);
        let signed = |one: &Request| one.headers.contains_key("authorization");
        assert!(sent.iter().all(signed));
    }
}

fn command_all(page: &MfaSettings) {
    page.retry();
    page.begin_setup();
    page.reconfigure(CODE.to_owned());
    page.confirm_setup(CODE.to_owned());
    page.disable(CODE.to_owned());
    page.cancel_setup();
    page.codes_saved();
}

#[test]
fn a_guest_gets_a_typed_error_and_nothing_is_sent() {
    run_paused(async {
        let (rig, mut script) = scripted();
        let page = rig.auth.open_mfa_settings();
        assert_eq!(page.state().failure, Some(MfaFailure::NotSignedIn));
        command_all(&page);
        settle().await;
        assert_eq!(page.state(), MfaSettingsState::signed_out());
        command_all(&page);
        settle().await;
        assert_eq!(*page.watch().borrow(), MfaSettingsState::signed_out());
        script.assert_quiet();
    });
}

async fn load_failed(answer: (u16, Value)) -> MfaFailure {
    let (rig, mut script) = scripted();
    sign_in_as(&rig, ADA);
    let page = rig.auth.open_mfa_settings();
    reply(&mut script, endpoint::MFA_STATUS, answer).await;
    let state = page.state();
    assert_eq!(state.phase, MfaPhase::Unavailable);
    page.retry();
    // The page keeps saying why while it tries again.
    assert_eq!(page.state(), state.doing(MfaActivity::Loading));
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
    assert_eq!(page.state(), shows(FACTOR_ON));
    state.failure.expect("failure")
}

#[test]
fn a_failed_load_says_why_and_can_be_retried() {
    let server = other(Failure::Failed(ErrorCode::ServerError));
    let cases = [
        (refused(500, "x"), server),
        (refused(504, "x"), other(Failure::NoAnswer)),
        ((200, json!("<html>")), other(Failure::Unexpected)),
        (
            (
                200,
                json!({"totpEnabled": "yes", "backupCodesRemaining": 1}),
            ),
            other(Failure::Unexpected),
        ),
    ];
    for (answer, wanted) in cases {
        assert_eq!(run_paused(load_failed(answer)), wanted);
    }
}

#[test]
fn a_load_that_cannot_reach_the_server_says_so() {
    run_paused(async {
        let (rig, mut script) = scripted();
        sign_in_as(&rig, ADA);
        let page = rig.auth.open_mfa_settings();
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        let wanted = shows(MfaPhase::Unavailable).failed(other(Failure::Offline));
        assert_eq!(page.state(), wanted);
    });
}

#[test]
fn a_set_up_refused_for_sure_leaves_the_status() {
    run_paused(async {
        let (_rig, mut script, page) = page(DISABLED).await;
        page.begin_setup();
        let busy = shows(FACTOR_OFF).doing(MfaActivity::StartingSetup);
        assert_eq!(page.state(), busy);
        reply(&mut script, endpoint::MFA_TOTP_SETUP, refused(429, "x")).await;
        let limited = other(Failure::RateLimited { wait: None });
        assert_eq!(page.state(), shows(FACTOR_OFF).failed(limited));
        script.assert_quiet();
        page.begin_setup();
        assert_eq!(page.state(), busy);
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        assert_eq!(
            page.state(),
            shows(FACTOR_OFF).failed(other(Failure::Offline))
        );
        script.assert_quiet();
    });
}

#[test]
fn a_set_up_in_doubt_reads_the_status_again() {
    run_paused(async {
        let (_rig, mut script, page) = page(DISABLED).await;
        page.begin_setup();
        script.next().await.fail(TransportFailure::Transient);
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(
            page.state(),
            shows(FACTOR_OFF).failed(other(Failure::NoAnswer))
        );
        page.begin_setup();
        script.next().await.fail(TransportFailure::Transient);
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        let unknown = shows(MfaPhase::Unavailable).failed(other(Failure::Offline));
        assert_eq!(page.state(), unknown);
        assert_nothing_shown(&page);
    });
}

#[test]
fn a_set_up_answer_that_is_not_the_apis_shows_nothing() {
    let bodies = [
        json!({"secret": "", "otpauthUri": link()}),
        // The shell opens the link, so no other scheme gets there.
        json!({"secret": SECRET, "otpauthUri": "https://evil.example/"}),
        json!("<html>"),
    ];
    for body in bodies {
        run_paused(set_up_unread(body));
    }
}

async fn set_up_unread(body: Value) {
    let (_rig, mut script, page) = page(DISABLED).await;
    page.begin_setup();
    reply(&mut script, endpoint::MFA_TOTP_SETUP, (201, body)).await;
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
    let unread = other(Failure::Unexpected);
    assert_eq!(page.state(), shows(FACTOR_OFF).failed(unread));
    assert_nothing_shown(&page);
}

async fn confirm_refused(answer: (u16, Value)) -> MfaFailure {
    let (_rig, mut script, page) = setting_up().await;
    page.confirm_setup(CODE.to_owned());
    reply(&mut script, endpoint::MFA_TOTP_VERIFY_SETUP, answer).await;
    // Never sent again by itself (`AUTH-C17`).
    script.assert_quiet();
    let state = page.state();
    assert_eq!(state.phase, MfaPhase::Setup);
    // The same secret, for the next code.
    assert_eq!(page.setup_secret().as_deref(), Some(SECRET));
    page.confirm_setup("654321".to_owned());
    let route = endpoint::MFA_TOTP_VERIFY_SETUP;
    reply(&mut script, route, (201, codes())).await;
    assert_eq!(page.state(), shows(MfaPhase::BackupCodes));
    state.failure.expect("failure")
}

#[test]
fn a_refused_code_keeps_the_set_up_for_the_next_one() {
    let list = json!({"message": ["code must be longer"], "error": "x", "statusCode": 400});
    let limited = other(Failure::RateLimited { wait: None });
    let cases = [
        (
            refused(401, "Invalid MFA verification code"),
            MfaFailure::WrongCode,
        ),
        (
            refused(401, "TOTP code already used"),
            MfaFailure::WrongCode,
        ),
        ((400, list), MfaFailure::WrongCode),
        (refused(429, "x"), limited),
        // It may have worked. The api takes a second code and hands out new backup codes.
        (refused(504, "x"), other(Failure::NoAnswer)),
    ];
    for (answer, wanted) in cases {
        assert_eq!(run_paused(confirm_refused(answer)), wanted);
    }
}

#[test]
fn a_set_up_the_server_does_not_have_is_left() {
    run_paused(async {
        let (_rig, mut script, page) = setting_up().await;
        page.confirm_setup(CODE.to_owned());
        let gone = refused(400, "MFA setup not started");
        reply(&mut script, endpoint::MFA_TOTP_VERIFY_SETUP, gone).await;
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(
            page.state(),
            shows(FACTOR_OFF).failed(other(Failure::Rejected))
        );
        assert_nothing_shown(&page);
    });
}

/// The api answers "Unauthorized" when it refuses the access token: the code was not looked at.
#[test]
fn a_refused_access_token_is_not_a_wrong_code_and_the_code_is_not_sent_again() {
    run_paused(async {
        let unauthorized = other(Failure::Failed(ErrorCode::Unauthorized));
        let (_rig, mut script, page) = setting_up().await;
        page.confirm_setup(CODE.to_owned());
        let refusal = refused(401, "Unauthorized");
        reply(&mut script, endpoint::MFA_TOTP_VERIFY_SETUP, refusal).await;
        // The status is read for its refresh of the token, not for what it says.
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(page.state(), shows(MfaPhase::Setup).failed(unauthorized));
        assert!(page.setup_secret().is_some());
        script.assert_quiet();
    });
}

fn confirmed(page: &MfaSettings, code: &str) -> MfaSettingsState {
    page.confirm_setup(code.to_owned());
    page.state()
}

#[test]
fn a_code_no_api_takes_is_a_field_error_and_is_not_sent() {
    run_paused(async {
        let (_rig, mut script, page) = setting_up().await;
        let cases = [("  ", CodeError::Missing), ("12345", CodeError::Malformed)];
        let seen = cases.map(|(code, _)| confirmed(&page, code));
        let wanted = cases.map(|(_, error)| shows(MfaPhase::Setup).refused(error));
        assert_eq!(seen, wanted);
        assert!(page.setup_secret().is_some());
        settle().await;
        script.assert_quiet();
        page.cancel_setup();
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
        page.disable(String::new());
        assert_eq!(page.state(), shows(FACTOR_ON).refused(CodeError::Missing));
        script.assert_quiet();
    });
}

#[test]
fn a_cancelled_set_up_wipes_the_secret_at_once_and_reads_the_status() {
    run_paused(async {
        let (_rig, mut script, page) = setting_up().await;
        page.cancel_setup();
        assert_eq!(page.state(), MfaSettingsState::loading());
        assert_nothing_shown(&page);
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(page.state(), shows(FACTOR_OFF));
    });
}

/// Turns it off with the server answering `answer`, and `now` to the status read after it.
async fn disabled(answer: (u16, Value), now: Option<&TotpStatus>) -> MfaSettingsState {
    let (_rig, mut script, page) = page(ENABLED).await;
    page.disable(CODE.to_owned());
    assert_eq!(page.state(), shows(FACTOR_ON).doing(MfaActivity::Disabling));
    reply(&mut script, endpoint::MFA_TOTP_DISABLE, answer).await;
    if let Some(now) = now {
        reply(&mut script, endpoint::MFA_STATUS, (200, status(now))).await;
    }
    script.assert_quiet();
    page.state()
}

#[test]
fn a_disable_ends_with_what_is_true() {
    let wrong = refused(401, "Invalid MFA verification code");
    let access = other(Failure::Failed(ErrorCode::Unauthorized));
    let cases = [
        ((201, json!({"enabled": false})), None, shows(FACTOR_OFF)),
        (wrong, None, shows(FACTOR_ON).failed(MfaFailure::WrongCode)),
        // In doubt: it worked, or it did not.
        (refused(504, "x"), Some(&DISABLED), shows(FACTOR_OFF)),
        (
            refused(504, "x"),
            Some(&ENABLED),
            shows(FACTOR_ON).failed(other(Failure::NoAnswer)),
        ),
        // Another device was first.
        (
            refused(400, "MFA is not enabled"),
            Some(&DISABLED),
            shows(FACTOR_OFF),
        ),
        (
            refused(401, "Unauthorized"),
            Some(&ENABLED),
            shows(FACTOR_ON).failed(access),
        ),
    ];
    for (answer, now, wanted) in cases {
        assert_eq!(run_paused(disabled(answer, now)), wanted);
    }
}

#[test]
fn a_disable_does_nothing_when_it_is_off() {
    run_paused(async {
        let (_rig, mut script, page) = page(DISABLED).await;
        page.disable(CODE.to_owned());
        page.confirm_setup(CODE.to_owned());
        page.retry();
        settle().await;
        assert_eq!(page.state(), shows(FACTOR_OFF));
        script.assert_quiet();
    });
}

const DISABLE: &str = endpoint::MFA_TOTP_DISABLE;
const SETUP: &str = endpoint::MFA_TOTP_SETUP;

fn turned_off() -> (u16, Value) {
    (201, json!({"enabled": false}))
}

/// What a set-up is refused with while the second factor is on (`mfaAlreadyEnabled`).
fn already_on() -> (u16, Value) {
    let message = "Two-factor authentication is already enabled";
    let (status, mut body) = refused(409, message);
    body["code"] = json!("MFA_ALREADY_ENABLED");
    (status, body)
}

/// Reconfigures with the server answering `disabled` to the code.
async fn reconfiguring(disabled: (u16, Value)) -> (Rig, Script, MfaSettings) {
    let (rig, mut script, page) = page(ENABLED).await;
    page.reconfigure(CODE.to_owned());
    let busy = shows(FACTOR_ON).doing(MfaActivity::StartingSetup);
    assert_eq!(page.state(), busy);
    reply(&mut script, DISABLE, disabled).await;
    (rig, script, page)
}

#[test]
fn a_reconfigure_turns_the_factor_off_and_then_sets_it_up() {
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(turned_off()).await;
        reply(&mut script, SETUP, (201, key())).await;
        assert_eq!(page.state(), shows(MfaPhase::Setup));
        assert_eq!(page.setup_secret().as_deref(), Some(SECRET));
        script.assert_quiet();
    });
}

/// The server does not answer the set-up yet.
#[test]
fn the_factor_shows_off_while_the_set_up_after_it_starts() {
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(turned_off()).await;
        let asked = script.next().await;
        assert_eq!(asked.request.url.path(), SETUP);
        let starting = shows(FACTOR_OFF).doing(MfaActivity::StartingSetup);
        assert_eq!(page.state(), starting);
        assert_eq!(*page.watch().borrow(), starting);
        // Still one thing at a time.
        page.begin_setup();
        page.reconfigure(CODE.to_owned());
        settle().await;
        script.assert_quiet();
        asked.reply(201, &key());
        settle().await;
        assert_eq!(page.state(), shows(MfaPhase::Setup));
    });
}

#[test]
fn a_wrong_code_reconfigures_nothing_and_keeps_the_user() {
    let list = json!({"message": ["code must be longer"], "error": "x", "statusCode": 400});
    let wrong = refused(401, "Invalid MFA verification code");
    for answer in [wrong, (400, list)] {
        run_paused(refused_reconfigure(answer));
    }
}

async fn refused_reconfigure(answer: (u16, Value)) {
    let (rig, mut script, page) = reconfiguring(answer).await;
    let failed = shows(FACTOR_ON).failed(MfaFailure::WrongCode);
    assert_eq!(page.state(), failed);
    // No set-up, no second try with the code and no refresh of the token (`AUTH-C17`).
    script.assert_quiet();
    assert!(rig.session.auth_state().current().user_id().is_some());
}

#[test]
fn a_code_no_api_takes_does_not_reconfigure() {
    run_paused(async {
        let (_rig, mut script, page) = page(ENABLED).await;
        page.reconfigure("12345".to_owned());
        assert_eq!(page.state(), shows(FACTOR_ON).refused(CodeError::Malformed));
        settle().await;
        script.assert_quiet();
    });
}

/// Reconfigures with the disable answered with `lost`, and `now` to the status read after it.
async fn in_doubt(lost: (u16, Value), now: TotpStatus) -> (Rig, Script, MfaSettings) {
    let (rig, mut script, page) = reconfiguring(lost).await;
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&now))).await;
    (rig, script, page)
}

async fn set_up_after_doubt(lost: (u16, Value)) {
    let (_rig, mut script, page) = in_doubt(lost, DISABLED).await;
    reply(&mut script, SETUP, (201, key())).await;
    assert_eq!(page.state(), shows(MfaPhase::Setup));
    script.assert_quiet();
}

#[test]
fn a_disable_in_doubt_sets_up_only_when_the_factor_is_off() {
    // The second one: another device turned it off first.
    for lost in [refused(504, "x"), refused(400, "MFA is not enabled")] {
        run_paused(set_up_after_doubt(lost));
    }
    run_paused(async {
        let (_rig, mut script, page) = in_doubt(refused(504, "x"), ENABLED).await;
        let failed = shows(FACTOR_ON).failed(other(Failure::NoAnswer));
        assert_eq!(page.state(), failed);
        script.assert_quiet();
    });
}

#[test]
fn a_disable_in_doubt_with_no_status_sets_nothing_up() {
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(refused(504, "x")).await;
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        let unknown = shows(MfaPhase::Unavailable).failed(other(Failure::Offline));
        assert_eq!(page.state(), unknown);
        script.assert_quiet();
    });
}

#[test]
fn a_set_up_that_fails_after_the_factor_went_off_says_it_is_off() {
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(turned_off()).await;
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        let offline = shows(FACTOR_OFF).failed(other(Failure::Offline));
        assert_eq!(page.state(), offline);
        script.assert_quiet();
    });
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(turned_off()).await;
        reply(&mut script, SETUP, refused(504, "x")).await;
        // Its status cannot be read either: the server said that it is off.
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        let lost = shows(FACTOR_OFF).failed(other(Failure::NoAnswer));
        assert_eq!(page.state(), lost);
        assert_nothing_shown(&page);
    });
}

#[test]
fn a_set_up_refused_because_the_factor_is_on_reads_the_status() {
    let told = shows(FACTOR_ON).failed(MfaFailure::AlreadyOn);
    run_paused(async {
        let (_rig, mut script, page) = page(DISABLED).await;
        page.begin_setup();
        reply(&mut script, SETUP, already_on()).await;
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
        assert_eq!(page.state(), told);
        script.assert_quiet();
    });
    // Turned on elsewhere between the two steps of a reconfigure.
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(turned_off()).await;
        reply(&mut script, SETUP, already_on()).await;
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
        assert_eq!(page.state(), told);
    });
    run_paused(async {
        let (_rig, mut script, page) = reconfiguring(turned_off()).await;
        reply(&mut script, SETUP, already_on()).await;
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        // The page must not say that it is off.
        assert_eq!(page.state().phase, MfaPhase::Unavailable);
    });
}

#[test]
fn a_factor_that_went_off_again_is_not_told_as_on() {
    run_paused(async {
        let (_rig, mut script, page) = page(DISABLED).await;
        page.begin_setup();
        reply(&mut script, SETUP, already_on()).await;
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        let general = shows(FACTOR_OFF).failed(other(Failure::Rejected));
        assert_eq!(page.state(), general);
    });
}

/// How a set-up refused with `answer` ends, with the second factor on.
async fn set_up_refused(answer: (u16, Value)) -> Option<MfaFailure> {
    let (_rig, mut script, page) = page(DISABLED).await;
    page.begin_setup();
    reply(&mut script, SETUP, answer).await;
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
    page.state().failure
}

#[test]
fn only_a_409_with_its_code_says_that_the_factor_is_on() {
    let coded = |code: &str| {
        let (status, mut body) = already_on();
        body["code"] = json!(code);
        (status, body)
    };
    let (_, own) = already_on();
    let unexpected = other(Failure::Unexpected);
    let cases = [
        (coded("MFA_ALREADY_ENABLED"), MfaFailure::AlreadyOn),
        (coded("REFRESH_IN_PROGRESS"), unexpected),
        (refused(409, "x"), unexpected),
        ((400, own.clone()), other(Failure::Rejected)),
        ((201, own), unexpected),
    ];
    for (answer, wanted) in cases {
        assert_eq!(run_paused(set_up_refused(answer)), Some(wanted));
    }
}

#[test]
fn each_command_needs_its_own_status() {
    run_paused(async {
        let (_rig, mut script, enabled) = page(ENABLED).await;
        enabled.begin_setup();
        settle().await;
        assert_eq!(enabled.state(), shows(FACTOR_ON));
        script.assert_quiet();
        let (_rig, mut script, disabled) = page(DISABLED).await;
        disabled.reconfigure(CODE.to_owned());
        settle().await;
        assert_eq!(disabled.state(), shows(FACTOR_OFF));
        script.assert_quiet();
    });
}

const RECALLED: Confirmation = Confirmation::InDoubt;
const VERIFY: &str = endpoint::MFA_TOTP_VERIFY_SETUP;

/// A confirmation answered with `lost`, and the same code again, which the api calls used.
async fn confirmed_unseen(lost: (u16, Value)) -> (Rig, Script, MfaSettings) {
    let (rig, mut script, page) = setting_up().await;
    page.confirm_setup(CODE.to_owned());
    reply(&mut script, VERIFY, lost).await;
    page.confirm_setup(CODE.to_owned());
    let used = refused(401, "TOTP code already used");
    reply(&mut script, VERIFY, used).await;
    let wrong = shows(MfaPhase::Setup).failed(MfaFailure::WrongCode);
    assert_eq!(page.state(), wrong.recalling(RECALLED));
    page.confirm_setup(String::new());
    page.cancel_setup();
    (rig, script, page)
}

async fn left_unseen(lost: (u16, Value)) {
    let (_rig, mut script, page) = confirmed_unseen(lost).await;
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
    let unseen = shows(FACTOR_ON).failed(MfaFailure::CodesNotSeen);
    assert_eq!(page.state(), unseen);
    // Reconfiguring settles it.
    page.reconfigure(CODE.to_owned());
    reply(&mut script, DISABLE, turned_off()).await;
    reply(&mut script, endpoint::MFA_TOTP_SETUP, (201, key())).await;
    page.cancel_setup();
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
    assert_eq!(page.state(), shows(FACTOR_ON));
}

#[test]
fn leaving_a_set_up_that_worked_unseen_says_so() {
    for lost in [refused(504, "x"), refused(500, "x")] {
        run_paused(left_unseen(lost));
    }
}

#[test]
fn codes_not_seen_are_remembered_through_a_failed_load() {
    run_paused(async {
        let (_rig, mut script, page) = confirmed_unseen(refused(504, "x")).await;
        script.next().await.fail(TransportFailure::Offline);
        settle().await;
        assert_eq!(page.state().failure, Some(other(Failure::Offline)));
        page.retry();
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&ENABLED))).await;
        assert_eq!(page.state().failure, Some(MfaFailure::CodesNotSeen));
    });
}

#[test]
fn a_lost_confirmation_that_did_nothing_says_nothing() {
    run_paused(async {
        let (_rig, mut script, page) = confirmed_unseen(refused(504, "x")).await;
        reply(&mut script, endpoint::MFA_STATUS, (200, status(&DISABLED))).await;
        assert_eq!(page.state(), shows(FACTOR_OFF));
    });
}

/// A confirmation answered with something unknown, and the status read after it.
async fn unknown_then(answer: (u16, Value), now: TotpStatus) -> Confirmation {
    let (_rig, mut script, page) = setting_up().await;
    page.confirm_setup(CODE.to_owned());
    reply(&mut script, VERIFY, answer).await;
    reply(&mut script, endpoint::MFA_STATUS, (200, status(&now))).await;
    let state = page.state();
    assert_eq!(state.phase, MfaPhase::Setup);
    assert_eq!(state.failure, Some(other(Failure::Unexpected)));
    script.assert_quiet();
    state.confirmation
}

#[test]
fn an_unknown_answer_to_a_code_is_not_a_wrong_code_and_reads_the_status() {
    let secret = || refused(401, "Failed to decrypt MFA secret");
    let empty = (201, json!({"enabled": true, "backupCodes": []}));
    let settled = Confirmation::Settled;
    assert_eq!(run_paused(unknown_then(secret(), DISABLED)), settled);
    assert_eq!(run_paused(unknown_then(empty, ENABLED)), RECALLED);
    let failed = shows(FACTOR_ON).failed(other(Failure::Unexpected));
    let disabled = run_paused(disabled(secret(), Some(&ENABLED)));
    assert_eq!(disabled, failed);
}
