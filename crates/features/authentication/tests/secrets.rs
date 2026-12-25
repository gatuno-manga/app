//! No password, email or token in a log line or a debug print. A binary of its own: it installs
//! the subscriber of the process, so the lines of every thread are seen.

#![cfg(test)]

use std::fmt::{Debug, Write as _};
use std::sync::{Arc, Mutex};

use gatuno_authentication::domain::{SignInInput, SignInOutcome, SignUpInput};
use gatuno_authentication::{Authentication, Wiring};
use gatuno_core::ServerAddress;
use gatuno_http::{Config, Http, endpoint};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on};
use serde_json::json;
use tokio::runtime::Handle;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt as _};

const EMAIL: &str = "secret-email@example.com";
const PASSWORD: &str = "Secret-passw0rd";
const TOKEN: &str = "secret-challenge-token";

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
    for secret in ["secret-email", "Secret-passw0rd", TOKEN] {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

fn built(api: &HttpMock) -> Authentication {
    let server = ServerAddress::new(&api.uri()).expect("address");
    let store = Arc::new(FakeSecretStore::new());
    let auth = TestAuth::SignedOut;
    let session = Session::with_auth_state(store, server.origin().clone(), &auth);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(server), "device-1");
    Authentication::build(Wiring {
        session,
        http: Arc::new(Http::build(config).expect("client")),
        runtime: Handle::current(),
    })
}

async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    let body = json!({"mfaRequired": true, "mfaType": "totp", "mfaToken": TOKEN});
    let mock = Mock::given(method("POST")).and(path(endpoint::SIGN_IN));
    let answer = ResponseTemplate::new(201).set_body_json(body);
    mock.respond_with(answer).mount(api.server()).await;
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
    let auth = built(&api);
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
}

#[test]
fn no_secret_is_logged() {
    let lines = Lines::default();
    let subscriber = tracing_subscriber::registry().with(lines.clone());
    tracing::subscriber::set_global_default(subscriber).expect("one subscriber");
    tracing::info!("the capture works");
    block_on(sign_in()).expect("runtime");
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
