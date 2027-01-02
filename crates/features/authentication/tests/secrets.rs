//! No password, email, token, code, TOTP secret or backup code in a log line or a debug print. A binary of its own: it installs
//! the subscriber of the process, so the lines of every thread are seen.

#![cfg(test)]

use std::fmt::{Debug, Write as _};
use std::sync::{Arc, Mutex};

use gatuno_authentication::domain::{
    BackupCodes, Code, MfaActivity, MfaPhase, SetupKey, SignInInput, SignInOutcome, SignUpInput,
};
use gatuno_authentication::{Authentication, MfaSettings, Wiring};
use gatuno_core::{ServerAddress, UserId};
use gatuno_http::{Config, Http, endpoint};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on};
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt as _};

const EMAIL: &str = "secret-email@example.com";
const PASSWORD: &str = "Secret-passw0rd";
const TOKEN: &str = "secret-challenge-token";
const CODE: &str = "secret-code";
const TOTP: &str = "SECRETTOTPKEY";
const BACKUP: &str = "SECRET-BACKUP";
const USER: &str = "aaaaaaaa-0000-4000-8000-000000000001";

#[derive(Debug, Default, Clone)]
struct Lines(Arc<Mutex<String>>);

struct Printer<'text>(&'text mut String);

impl Visit for Printer<'_> {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        writeln!(self.0, "{field}={value:?}").expect("write");
    }
}

impl<S: Subscriber> Layer<S> for Lines {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let mut lines = self.0.lock().expect("lock");
        event.record(&mut Printer(&mut lines));
    }
}

fn assert_clean(text: &str) {
    for secret in ["secret-email", "Secret-passw0rd", TOKEN, CODE, TOTP, BACKUP] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

fn built(api: &HttpMock, auth: &TestAuth) -> Authentication {
    let server = ServerAddress::new(&api.uri()).expect("address");
    let store = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(store, server.origin().clone(), auth);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(server), "device-1");
    Authentication::build(Wiring {
        session,
        http: Arc::new(Http::build(config).expect("client")),
        runtime: Handle::current(),
    })
}

fn answers() -> [(&'static str, &'static str, Value); 5] {
    let body = json!({"mfaRequired": true, "mfaType": "totp", "mfaToken": TOKEN});
    let link = format!("otpauth://totp/Gatuno:{EMAIL}?secret={TOTP}");
    [
        ("POST", endpoint::SIGN_IN, body),
        (
            "GET",
            endpoint::MFA_STATUS,
            json!({"totpEnabled": true, "backupCodesRemaining": 8}),
        ),
        (
            "POST",
            endpoint::MFA_TOTP_SETUP,
            json!({"secret": TOTP, "otpauthUri": link}),
        ),
        (
            "POST",
            endpoint::MFA_TOTP_VERIFY_SETUP,
            json!({"enabled": true, "backupCodes": [BACKUP]}),
        ),
        (
            "POST",
            endpoint::MFA_TOTP_DISABLE,
            json!({"enabled": false}),
        ),
    ]
}

async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    for (verb, route, body) in answers() {
        let answer = ResponseTemplate::new(200).set_body_json(body);
        let mock = Mock::given(method(verb)).and(path(route));
        mock.respond_with(answer).mount(api.server()).await;
    }
    api
}

fn sign_in_input() -> SignInInput {
    SignInInput {
        email: EMAIL.to_owned(),
        password: PASSWORD.to_owned(),
    }
}

/// Signs in to a challenge, printing everything on the way.
async fn sign_in() {
    let api = server().await;
    let auth = built(&api, &TestAuth::SignedOut);
    let screen = auth.open_sign_in();
    screen.submit(sign_in_input());
    assert_clean(&format!("{screen:?}"));
    let mut state = screen.watch();
    state
        .wait_for(|state| state.outcome.is_some())
        .await
        .map(drop)
        .expect("open");
    let outcome = screen.state().outcome;
    assert_eq!(outcome, Some(SignInOutcome::MfaRequired));
    assert_clean(&format!("{screen:?} {auth:?} {:?}", auth.challenge()));
    verify(&auth).await;
}

/// Sends a code the server does not take: the mock has no such route, so it answers 404.
async fn verify(auth: &Authentication) {
    let screen = auth.open_mfa_challenge();
    screen.verify(CODE.to_owned());
    assert_clean(&format!("{screen:?} {:?}", screen.state()));
    let mut state = screen.watch();
    let ended = state.wait_for(|state| state.outcome.is_some()).await;
    assert_clean(&format!("{ended:?}"));
    drop(ended);
    assert_clean(&format!("{screen:?} {auth:?}"));
}

async fn status(page: &MfaSettings) {
    until(page, |phase| matches!(phase, MfaPhase::Status(_))).await;
}

async fn until(page: &MfaSettings, wanted: fn(&MfaPhase) -> bool) {
    let mut state = page.watch();
    let there = state.wait_for(|state| {
        let idle = state.activity == MfaActivity::Idle;
        idle && wanted(&state.phase)
    });
    assert_clean(&format!("{:?}", there.await.expect("open")));
    assert_clean(&format!("{page:?} {:?}", page.state()));
}

fn user() -> TestAuth {
    TestAuth::SignedIn {
        user_id: UserId::new(USER).expect("user"),
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    }
}

/// Sets the second factor up and turns it off, printing everything on the way.
async fn set_up() {
    let api = server().await;
    let page = built(&api, &user()).open_mfa_settings();
    status(&page).await;
    page.reconfigure(CODE.to_owned());
    assert_clean(&format!("{page:?} {:?}", page.state()));
    until(&page, |phase| *phase == MfaPhase::Setup).await;
    assert_eq!(page.setup_secret().as_deref(), Some(TOTP));
    page.confirm_setup(CODE.to_owned());
    until(&page, |phase| *phase == MfaPhase::BackupCodes).await;
    assert_eq!(page.backup_codes(), [BACKUP]);
    turn_off(&page).await;
}

async fn turn_off(page: &MfaSettings) {
    page.codes_saved();
    status(page).await;
    page.disable(CODE.to_owned());
    status(page).await;
}

#[test]
fn no_secret_is_logged() {
    let lines = Lines::default();
    let subscriber = tracing_subscriber::registry().with(lines.clone());
    tracing::subscriber::set_global_default(subscriber).expect("one subscriber");
    tracing::info!("the capture works");
    block_on(sign_in()).expect("runtime");
    block_on(set_up()).expect("runtime");
    assert_logged_clean(&lines);
}

fn assert_logged_clean(lines: &Lines) {
    let logged = lines.0.lock().expect("lock").clone();
    assert!(logged.contains("the capture works"));
    assert_clean(&logged);
}

#[test]
fn no_form_prints_its_values() {
    let sign_up = SignUpInput {
        email: EMAIL.to_owned(),
        password: PASSWORD.to_owned(),
        confirmation: PASSWORD.to_owned(),
    };
    let account = sign_in_input().check();
    assert_clean(&format!("{:?} {sign_up:?} {account:?}", sign_in_input()));
}

#[test]
fn no_secret_of_the_second_factor_prints_itself() {
    let key = SetupKey {
        secret: TOTP.to_owned(),
        link: format!("otpauth://totp/x?secret={TOTP}"),
    };
    let codes = BackupCodes(vec![BACKUP.to_owned()]);
    let code = Code::check(CODE).expect("code");
    assert_eq!(code.expose(), CODE);
    assert_clean(&format!("{key:?} {codes:?} {code:?}"));
}
