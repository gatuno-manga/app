//! The browse object over real parts: a session, the client, `content` and an in-memory store.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::new_without_default,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_browse::application::Screen;
use gatuno_browse::domain::{Load, State};
use gatuno_browse::{Browse, Wiring};
use gatuno_content::{Content, Wiring as ContentWiring};
use gatuno_core::ServerAddress;
use gatuno_http::{Config, Http};
use gatuno_preferences::Settings;
use gatuno_progress::Progress;
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{header, method, path, query_param};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, in_memory_store, recorded_with};
use serde_json::{Value, json};
use tokio::runtime::Handle;

use crate::common::{USER_A, USER_B, titles};

/// Runs a scenario on a runtime with a real clock, which the real client needs.
pub fn real<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

/// A book as `GET /books` sends it.
fn book_json(title: &str, number: usize) -> Value {
    recorded_with(
        "book",
        &json!({
            "id": format!("b0000000-0000-4000-8000-{number:012}"), "title": title,
            "description": null, "cover": null, "coverMetadata": null,
            "type": "manga", "publication": 1988, "totalChapters": 12,
            "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
            "authors": [], "tags": [], "sensitiveContent": [],
        }),
    )
    .expect("recorded")
}

/// One page of two, or the only one, holding the book `title`.
fn page_json(title: &str, (page, last): (usize, usize)) -> Value {
    recorded_with(
        "books",
        &json!({
            "data": [book_json(title, page)],
            "metadata": {"total": last, "page": page, "lastPage": last},
        }),
    )
    .expect("recorded")
}

fn listing(title: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(page_json(title, (1, 1)))
}

/// Answers the list for the token of `user` with one book named `title`, after `delay`.
async fn serve_user(api: &HttpMock, user: &str, (title, delay): (&str, Duration)) {
    let bearer = format!("Bearer {}", token_of(user, &[]).expose());
    let mock = Mock::given(method("GET"))
        .and(path("/books"))
        .and(header("authorization", bearer.as_str()));
    mock.respond_with(listing(title).set_delay(delay))
        .mount(api.server())
        .await;
}

/// A server whose list depends on who asks: "Of A" (after `delay`), "Of B" or, for a guest,
/// "Of everyone".
pub async fn per_user(delay: Duration) -> HttpMock {
    let api = HttpMock::start().await;
    serve_user(&api, USER_A, ("Of A", delay)).await;
    serve_user(&api, USER_B, ("Of B", Duration::ZERO)).await;
    // The first mock that matches answers, so this one is for a request without a known token.
    let guest = Mock::given(method("GET")).and(path("/books"));
    guest
        .respond_with(listing("Of everyone"))
        .mount(api.server())
        .await;
    api
}

/// A server with two pages of one book each: "One" and "Two".
pub async fn two_pages() -> HttpMock {
    let api = HttpMock::start().await;
    for (page, title) in [(1, "One"), (2, "Two")] {
        let mock = Mock::given(method("GET"))
            .and(path("/books"))
            .and(query_param("page", page.to_string()));
        let answer = ResponseTemplate::new(200).set_body_json(page_json(title, (page, 2)));
        mock.respond_with(answer).mount(api.server()).await;
    }
    api
}

/// The access token of `user` with `roles`, as the session reads it.
fn token_of(user: &str, roles: &[&str]) -> Token {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let payload = json!({"sub": user, "roles": roles, "exp": u64::MAX});
    Token::new(format!(
        "{}.{}.sig",
        part(&json!({"alg": "none"})),
        part(&payload)
    ))
}

/// What outlives a restart of the app: the store and the settings.
#[derive(Debug, Clone)]
pub struct Kept {
    /// The store.
    pub database: Arc<Database>,
    /// The settings.
    pub settings: Arc<Settings>,
}

impl Kept {
    /// A fresh device.
    pub fn new() -> Self {
        Self {
            database: Arc::new(
                in_memory_store(&[Content::set(), Progress::set(), Browse::set()]).expect("store"),
            ),
            settings: crate::common::settings(),
        }
    }
}

/// The books and the reading progress over what the device `kept`.
fn domains(kept: &Kept, session: &Arc<Session>, http: &Arc<Http>) -> (Content, Arc<Progress>) {
    let content = Content::build(ContentWiring {
        database: Arc::clone(&kept.database),
        session: Arc::clone(session),
        http: Arc::clone(http),
        settings: Arc::clone(&kept.settings),
    });
    let progress = Progress::build(Arc::clone(&kept.database), Arc::clone(session));
    (content, Arc::new(progress))
}

/// A start of the app.
#[derive(Debug)]
pub struct Rig {
    /// The session.
    pub session: Arc<Session>,
    /// Reading progress, over the same store and session.
    pub progress: Arc<Progress>,
    /// The object under test.
    pub browse: Browse,
    /// The client.
    pub http: Arc<Http>,
    server: ServerAddress,
}

impl Rig {
    /// A fresh device on `server`, nobody signed in.
    pub fn on(server: &str) -> Self {
        Self::over(server, &Kept::new(), Arc::new(FakeSecretStore::new()))
    }

    /// A start on `server` over what the device `kept`, nobody signed in.
    pub fn over(server: &str, kept: &Kept, secrets: Arc<dyn SecretStore>) -> Self {
        let server = ServerAddress::new(server).expect("address");
        let origin = server.origin().clone();
        let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
        let session = Arc::new(session.expect("session"));
        let config = Config::new(Arc::clone(&session), Some(server.clone()), "device-1");
        let http = Arc::new(Http::build(config).expect("client"));
        let (content, progress) = domains(kept, &session, &http);
        let browse = Browse::build(Wiring {
            database: Arc::clone(&kept.database),
            content: Arc::new(content),
            progress: Arc::clone(&progress),
            session: Arc::clone(&session),
            http: Arc::clone(&http),
            runtime: Handle::current(),
        });
        Self {
            session,
            progress,
            browse,
            http,
            server,
        }
    }

    /// Stores tokens of `user`: a sign-in, or a refresh when `user` is signed in already.
    pub fn sign_in(&self, user: &str, roles: &[&str]) {
        let held = Credentials::new(
            self.server.origin().clone(),
            token_of(user, roles),
            Token::new("refresh"),
        );
        self.session.store_sign_in(held).expect("stored");
    }

    /// The one step of the sign-out sequence that changes the auth state.
    pub fn sign_out(&self) {
        self.session.detach().cleared().expect("cleared");
    }
}

/// The state once `wanted` holds.
///
/// # Panics
/// When it does not in 10 seconds.
pub async fn until(screen: &Screen, wanted: impl Fn(&State) -> bool) -> State {
    let mut states = screen.watch();
    let found = tokio::time::timeout(Duration::from_secs(10), states.wait_for(wanted))
        .await
        .expect("the state comes")
        .expect("the screen is alive");
    found.clone()
}

/// The titles once the list is ready.
pub async fn ready(screen: &Screen) -> Vec<String> {
    titles(&until(screen, |state| matches!(state.load, Load::Ready(_))).await)
}

/// Waits until the list holds exactly the book `title`.
pub async fn holds(screen: &Screen, title: &str) {
    until(screen, |state| titles(state) == [title]).await;
}
