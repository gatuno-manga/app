//! The account: a refused sign-in, the profile and its images, the book requests, the read mark,
//! and the second factor from its set-up to a sign-in on another device.

use std::process::Command;

use gatuno_account::{ImageKind, Loaded};
use gatuno_authentication::domain::{
    ChallengeFailure, ChallengeOutcome, ChallengeState, Failure, MfaFailure, MfaPhase,
    SignInOutcome, TotpStatus,
};
use gatuno_authentication::{MfaChallenge, MfaSettings};
use gatuno_book_requests::domain::{Field, FormState, Load, Stage, Status};
use gatuno_core::ErrorCode;
use serde_json::{Value, json};

use crate::app::{App, BOOK, PASSWORD, chapter, email, run, signed_in, until};

/// The picture an upload sends: one pixel.
const PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x64, 0xF8, 0xCF, 0x50,
    0x0F, 0x00, 0x03, 0x86, 0x01, 0x80, 0x5A, 0x34, 0x7D, 0x6B, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_profile_is_read_and_takes_an_avatar_and_a_banner() {
    run(async {
        let app = signed_in().await;
        let Loaded { profile, .. } = app.account.refresh().await.expect("profile");
        assert_eq!(profile.email, email());
        assert!(profile.roles.contains(&"user".to_owned()));
        let file = app.directory.path().join("picture.png");
        std::fs::write(&file, PNG).expect("file");
        let avatar = app.account.upload(ImageKind::Avatar, &file).await;
        assert!(avatar.expect("avatar").avatar_url.is_some());
        let banner = app.account.upload(ImageKind::Banner, &file).await;
        assert!(banner.expect("banner").banner_url.is_some());
    });
}

fn is_answered(state: &FormState) -> bool {
    state.stage == Stage::Sent || state.error.is_some()
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_book_request_is_created_and_then_listed() {
    run(async {
        let app = signed_in().await;
        let form = app.requests.open_form();
        form.set(Field::Title, "Akira");
        form.set(Field::Url, "https://books.example.com/akira");
        form.set(Field::Reason, "It is good");
        form.submit();
        let state = until(form.watch(), is_answered).await;
        assert_eq!((state.stage, state.error), (Stage::Sent, None));
        let list = app.requests.open_list();
        let state = until(list.watch(), |state| matches!(state.load, Load::Ready(_))).await;
        let request = state.requests.first().expect("the request");
        assert_eq!(request.title, "Akira");
        assert_eq!(request.reason.as_deref(), Some("It is good"));
        assert_eq!(request.status, Status::Pending);
        assert!(request.created_at.is_some());
    });
}

async fn posted(app: &App, route: &str, body: &Value) -> Value {
    let request = app.http.post(route).body(body.to_string());
    let request = request.header("content-type", "application/json");
    let answer = request.send().await.expect("accepted");
    serde_json::from_slice(answer.body()).expect("json")
}

/// The routes of the progress, which no crate calls yet: the methods and the bodies they will
/// have. `POST /chapters/batch/read` is not here: up to v2.7.0 it answers 404 (gatuno-manga/api
/// PR 256).
#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_read_mark_and_a_reading_position_are_taken() {
    run(async {
        let app = signed_in().await;
        let mark = format!("/chapters/{}/read", chapter(1));
        app.http.post(&mark).send().await.expect("marked");
        app.http.delete(&mark).send().await.expect("unmarked");
        let place = json!({"chapterId": chapter(1).as_str(), "bookId": BOOK, "pageIndex": 1,
            "totalPages": 2, "completed": false});
        let saved = posted(app, "/users/me/reading-progress", &place).await;
        assert_eq!(saved["data"]["pageIndex"], 1);
        let all = app.http.get("/users/me/reading-progress").send().await;
        let all: Value = serde_json::from_slice(all.expect("progress").body()).expect("json");
        assert_eq!(all["data"].as_array().map(Vec::len), Some(1));
        let pushed = posted(app, "/sync/push", &json!({"readingProgress": [place]})).await;
        assert!(pushed["results"]["readingProgress"].is_array(), "{pushed}");
        app.http.get("/sync/pull").send().await.expect("pulled");
    });
}

/// The code an authenticator shows now for `secret`.
fn code_of(secret: &str) -> String {
    const SCRIPT: &str = "import base64,hmac,struct,sys,time\n\
        s=sys.argv[1]; key=base64.b32decode(s+'='*(-len(s)%8))\n\
        d=hmac.new(key,struct.pack('>Q',int(time.time())//30),'sha1').digest(); o=d[-1]&15\n\
        print('%06d'%((struct.unpack('>I',d[o:o+4])[0]&0x7fffffff)%10**6),end='')";
    let run = Command::new("python3")
        .args(["-I", "-c", SCRIPT, secret])
        .output();
    String::from_utf8(run.expect("python3").stdout).expect("digits")
}

async fn phase(page: &MfaSettings, wanted: impl Fn(MfaPhase) -> bool + Send + Sync) {
    let state = until(page.watch(), |state| {
        wanted(state.phase) || state.failure.is_some()
    });
    let state = state.await;
    assert!(wanted(state.phase), "{state:?}");
}

fn is_off(phase: MfaPhase) -> bool {
    phase == MfaPhase::Status(TotpStatus::Disabled)
}

const fn is_on(phase: MfaPhase) -> bool {
    matches!(phase, MfaPhase::Status(TotpStatus::Enabled { .. }))
}

/// Turns the factor on, with a wrong code first, and gives the backup codes.
async fn turned_on(page: &MfaSettings) -> Vec<String> {
    phase(page, is_off).await;
    page.begin_setup();
    phase(page, |phase| phase == MfaPhase::Setup).await;
    page.confirm_setup("000000".to_owned());
    let refused = until(page.watch(), |state| state.failure.is_some()).await;
    assert_eq!(refused.failure, Some(MfaFailure::WrongCode));
    let secret = page.setup_secret().expect("secret");
    page.confirm_setup(code_of(&secret));
    until(page.watch(), |state| state.phase == MfaPhase::BackupCodes).await;
    let codes = page.backup_codes();
    page.codes_saved();
    codes
}

/// What the challenge screen ends on when `code` is typed.
async fn answers(screen: &MfaChallenge, code: &str) -> Option<ChallengeOutcome> {
    screen.verify(code.to_owned());
    let ended = |state: &ChallengeState| *state != ChallengeState::busy();
    until(screen.watch(), ended).await.outcome
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_second_factor_is_set_up_asked_on_another_device_and_turned_off() {
    run(async {
        let page = signed_in().await.authentication.open_mfa_settings();
        let codes = turned_on(&page).await;
        let other = App::on("contract-other");
        let asked = other.sign_in((email(), PASSWORD)).await;
        assert_eq!(asked, SignInOutcome::MfaRequired);
        let screen = other.authentication.open_mfa_challenge();
        let wrong = ChallengeOutcome::Failed(ChallengeFailure::WrongCode);
        assert_eq!(answers(&screen, "000000").await, Some(wrong));
        let right = answers(&screen, &codes[0]).await;
        assert_eq!(right, Some(ChallengeOutcome::SignedIn));
        phase(&page, is_on).await;
        page.disable(codes[1].clone());
        phase(&page, is_off).await;
    });
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn a_wrong_password_and_a_call_with_no_session_are_refused() {
    run(async {
        signed_in().await;
        let app = App::on("contract-guest");
        let wrong = app.sign_in((email(), "MyP@ssw0rd-no")).await;
        assert_eq!(wrong, SignInOutcome::Failed(Failure::InvalidCredentials));
        let profile = app.http.get("/users/me").send().await;
        let code = profile.expect_err("refused").code();
        assert_eq!(code, ErrorCode::Unauthorized);
    });
}
