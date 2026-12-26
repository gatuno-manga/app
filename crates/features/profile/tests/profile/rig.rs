//! The profile object over real parts, and a server that answers per user.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_account::{Account, ImageKind, Wiring as AccountWiring};
use gatuno_core::ServerAddress;
use gatuno_http::{Config, Http};
use gatuno_profile::domain::{Admission, Identity, Known, State, UploadId, UploadStatus};
use gatuno_profile::{Profile, Screen, Wiring};
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{header, method, path};
use gatuno_testkit::wiremock::{Mock, MockBuilder, Request, Respond, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, in_memory_store};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Handle;

/// Only reached when the code under test is broken.
pub const LIMIT: Duration = Duration::from_secs(20);
/// The first user.
pub const ANA: &str = "123e4567-e89b-12d3-a456-426614174000";
/// The second user.
pub const BRUNO: &str = "223e4567-e89b-12d3-a456-426614174000";
/// The avatar of a user before any upload.
pub const OLD: &str = "https://cdn.example/old.png";
/// The avatar an upload gives.
pub const NEW: &str = "https://cdn.example/new.png";
/// The first bytes of a PNG file, and some more.
pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";

const PROFILE: &str = "/users/me";

/// Runs a scenario on a runtime with a real clock, which the real client needs.
pub fn real<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

fn name_of(user: &str) -> &'static str {
    if user == ANA { "Ana" } else { "Bruno" }
}

/// The profile of `user` with the avatar `avatar`, as the api sends it.
///
/// It is `toUserProfile` of
/// `users/application/mappers/user-resources.mapper.ts` in the envelope of
/// `DataEnvelopeInterceptor`, gatuno-manga/api at f130d7f8a96dbf7e695bbe066117f31d1417029a.
pub fn profile_json(user: &str, avatar: &str) -> Value {
    json!({"data": {
        "id": user, "userName": name_of(user).to_lowercase(), "name": name_of(user),
        "email": format!("{}@example.com", name_of(user).to_lowercase()),
        "roles": [{"id": "5f1c1c52-0000-4000-8000-000000000002", "name": "user",
                   "maxWeightSensitiveContent": 0}],
        "permissions": [], "maxWeightSensitiveContent": 0,
        "profileImagePath": "a.png", "profileImageMetadata": null, "profileImageUrl": avatar,
        "profileBannerPath": null, "profileBannerMetadata": null, "profileBannerUrl": null,
        "preferredLanguage": null, "contentLanguages": [], "preferences": {},
        "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
    }, "meta": null, "links": null})
}

/// What the page shows of `user` with the avatar `avatar`.
pub fn known(user: &str, avatar: &str) -> Identity {
    Identity::Known(Known {
        display_name: name_of(user).to_owned(),
        email: format!("{}@example.com", name_of(user).to_lowercase()),
        avatar_url: Some(avatar.to_owned()),
        banner_url: None,
    })
}

/// A 200 answer with the profile of `user`.
pub fn profile(user: &str, avatar: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(profile_json(user, avatar))
}

/// The access token of `user`, as the session reads it.
fn token_of(user: &str) -> String {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let payload = json!({"sub": user, "roles": ["user"], "exp": u64::MAX});
    format!("{}.{}.sig", part(&json!({"alg": "none"})), part(&payload))
}

fn asked_by(user: &str, verb: &str, route: &str) -> MockBuilder {
    let bearer = format!("Bearer {}", token_of(user));
    Mock::given(method(verb))
        .and(path(route))
        .and(header("authorization", bearer.as_str()))
}

/// Answers every profile request of `user`.
pub async fn serve_me(api: &HttpMock, user: &str, answer: impl Respond + 'static) {
    let mock = asked_by(user, "GET", PROFILE).respond_with(answer);
    mock.mount(api.server()).await;
}

/// Answers every later profile request of `user` with `answer` instead of what [`serve_me`] gave.
/// Works once for each test.
///
/// Not a reset of the server: that drops the health stub too, and a liveness probe that comes
/// after it gets a 404, which makes the client offline, so the page keeps the cached profile.
pub async fn serve_me_now(api: &HttpMock, user: &str, answer: impl Respond + 'static) {
    let mock = asked_by(user, "GET", PROFILE).respond_with(answer);
    mock.with_priority(1).mount(api.server()).await;
}

/// Answers the uploads of `kind` by `user`.
pub async fn serve_upload(
    api: &HttpMock,
    (user, kind): (&str, ImageKind),
    answer: impl Respond + 'static,
) {
    let mock = asked_by(user, "PATCH", route_of(kind)).respond_with(answer);
    mock.mount(api.server()).await;
}

const fn route_of(kind: ImageKind) -> &'static str {
    match kind {
        ImageKind::Avatar => "/users/me/avatar",
        ImageKind::Banner => "/users/me/banner",
    }
}

/// How many uploads of `kind` the server got.
pub async fn uploads(api: &HttpMock, kind: ImageKind) -> usize {
    api.request_count(route_of(kind)).await
}

/// How many profile requests the server got.
pub async fn fetches(api: &HttpMock) -> usize {
    api.request_count(PROFILE).await
}

/// Waits until the server got `count` profile requests.
pub async fn fetched(api: &HttpMock, count: usize) {
    let reached = tokio::time::timeout(LIMIT, fetched_by(api, count));
    reached.await.expect("the requests come");
}

async fn fetched_by(api: &HttpMock, count: usize) {
    while fetches(api).await < count {
        quiet().await;
    }
}

/// A server with the profile of both users.
pub async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    serve_me(&api, ANA, profile(ANA, OLD)).await;
    serve_me(&api, BRUNO, profile(BRUNO, OLD)).await;
    api
}

/// The store of a fresh device, which outlives a restart of the app.
pub fn store() -> Arc<Database> {
    Arc::new(in_memory_store(&[Account::set()]).expect("store"))
}

/// A start of the app.
#[derive(Debug)]
pub struct Rig {
    /// The session.
    pub session: Arc<Session>,
    /// The client.
    pub http: Arc<Http>,
    /// The profile domain object.
    pub account: Arc<Account>,
    /// The object under test.
    pub profile: Profile,
    server: ServerAddress,
}

impl Rig {
    /// A fresh device on `server` with `user` signed in.
    pub fn on(server: &str, user: Option<&str>) -> Self {
        Self::over(server, &store(), (user, Arc::new(FakeSecretStore::new())))
    }

    /// A start on `server` over the store of the device, with `user` signed in.
    pub fn over(
        server: &str,
        database: &Arc<Database>,
        (user, secrets): (Option<&str>, Arc<dyn SecretStore>),
    ) -> Self {
        let server = ServerAddress::new(server).expect("address");
        let origin = server.origin().clone();
        let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
        let session = Arc::new(session.expect("session"));
        signed_in(&session, &server, user);
        let config = Config::new(Arc::clone(&session), Some(server.clone()), "device-1");
        let http = Arc::new(Http::build(config).expect("client"));
        let account = account_over(database, &session, &http);
        let profile = Profile::build(Wiring {
            account: Arc::clone(&account),
            session: Arc::clone(&session),
            http: Arc::clone(&http),
            runtime: Handle::current(),
        });
        Self {
            session,
            http,
            account,
            profile,
            server,
        }
    }

    /// Signs `user` in.
    pub fn sign_in(&self, user: &str) {
        store_tokens(&self.session, &self.server, user);
    }

    /// The one step of the sign-out sequence that changes the auth state.
    pub fn sign_out(&self) {
        self.session.detach().cleared().expect("cleared");
    }
}

fn account_over(
    database: &Arc<Database>,
    session: &Arc<Session>,
    http: &Arc<Http>,
) -> Arc<Account> {
    let wiring = AccountWiring {
        database: Arc::clone(database),
        session: Arc::clone(session),
        http: Arc::clone(http),
    };
    Arc::new(Account::build(wiring, &Handle::current()))
}

/// Signs `user` in before anything is built over the session, or leaves it to a guest.
fn signed_in(session: &Session, server: &ServerAddress, user: Option<&str>) {
    if let Some(user) = user {
        store_tokens(session, server, user);
    }
}

fn store_tokens(session: &Session, server: &ServerAddress, user: &str) {
    let access = Token::new(token_of(user));
    let held = Credentials::new(server.origin().clone(), access, Token::new("refresh"));
    session.store_sign_in(held).expect("stored");
}

/// The state once `wanted` holds.
pub async fn until(screen: &Screen, wanted: impl Fn(&State) -> bool) -> State {
    let mut states = screen.watch();
    let found = tokio::time::timeout(LIMIT, states.wait_for(wanted))
        .await
        .expect("the state comes")
        .expect("the screen is alive");
    found.clone()
}

/// Waits until the page shows `identity`.
pub async fn shows(screen: &Screen, identity: &Identity) -> State {
    until(screen, |state| state.identity == *identity).await
}

/// The state once no upload runs.
pub async fn uploaded(screen: &Screen) -> State {
    until(screen, |state| {
        (state.avatar_upload, state.banner_upload) == (UploadStatus::Idle, UploadStatus::Idle)
    })
    .await
}

/// Time for something that must not happen to happen.
pub async fn quiet() {
    tokio::time::sleep(Duration::from_millis(150)).await;
}

/// A page that shows Ana, whose own refresh and the fetch of the sign-in have ended.
pub async fn showing_ana(api: &HttpMock) -> (Rig, Screen) {
    let rig = Rig::on(&api.uri(), Some(ANA));
    let screen = rig.profile.open();
    shows(&screen, &known(ANA, OLD)).await;
    fetched(api, 2).await;
    quiet().await;
    (rig, screen)
}

/// A picked image, in a directory of its own.
#[derive(Debug)]
pub struct Picked {
    _directory: TempDir,
    /// The file.
    pub path: PathBuf,
}

/// A picked file that holds `bytes`.
pub fn picked(bytes: &[u8]) -> Picked {
    let directory = TempDir::new().expect("directory");
    let path = directory.path().join("picked.jpg");
    std::fs::write(&path, bytes).expect("written");
    Picked {
        _directory: directory,
        path,
    }
}

impl Picked {
    /// Uploads the file as `kind`.
    pub fn upload(&self, screen: &Screen, kind: ImageKind) -> Admission {
        screen.upload(kind, self.path.clone())
    }

    /// Uploads the file as `kind`, which must be taken.
    pub fn start(&self, screen: &Screen, kind: ImageKind) -> UploadId {
        match self.upload(screen, kind) {
            Admission::Started(upload) => upload,
            Admission::Ignored => panic!("the upload was ignored"),
        }
    }

    /// How many handles this process holds on the file. It says nothing of the bytes read from
    /// it: `scripted` follows those.
    pub fn handles(&self) -> usize {
        let held = std::fs::read_dir("/proc/self/fd").expect("handles");
        held.filter_map(|entry| std::fs::read_link(entry.ok()?.path()).ok())
            .filter(|target| *target == self.path)
            .count()
    }
}

/// An answer the server holds back until the test opens it. The mock server serves nothing else
/// meanwhile; a test that needs it to gives the answer a delay instead.
#[derive(Debug)]
pub struct Held {
    answer: ResponseTemplate,
    arrived: Mutex<Sender<()>>,
    gate: Arc<Gate>,
}

/// The test's side of a [`Held`]. Dropping it opens the answer, so a failed test ends.
#[derive(Debug)]
pub struct Hold {
    arrived: Option<Receiver<()>>,
    gate: Arc<Gate>,
}

/// Whether held answers go out.
#[derive(Debug, Default)]
struct Gate {
    open: Mutex<bool>,
    moved: Condvar,
}

impl Gate {
    fn lock(&self) -> MutexGuard<'_, bool> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait(&self) {
        let waited = self
            .moved
            .wait_timeout_while(self.lock(), LIMIT, |open| !*open);
        drop(waited);
    }
}

/// `answer`, held back, and the handle that tells when a request waits for it.
pub fn held(answer: ResponseTemplate) -> (Held, Hold) {
    let (told, arrived) = channel();
    let gate = Arc::new(Gate::default());
    let held = Held {
        answer,
        arrived: Mutex::new(told),
        gate: Arc::clone(&gate),
    };
    let arrived = Some(arrived);
    (held, Hold { arrived, gate })
}

impl Respond for Held {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        let told = self.arrived.lock().unwrap_or_else(PoisonError::into_inner);
        // Nobody listens once the test has seen the request.
        told.send(()).unwrap_or(());
        drop(told);
        self.gate.wait();
        self.answer.clone()
    }
}

impl Hold {
    /// Waits until a request is held.
    pub async fn arrived(&mut self) {
        let arrived = self.arrived.take().expect("waited once");
        let waiting = tokio::task::spawn_blocking(move || arrived.recv_timeout(LIMIT));
        waiting.await.expect("joined").expect("a request came");
    }

    /// Lets the held answers go.
    pub fn open(&self) {
        *self.gate.lock() = true;
        self.gate.moved.notify_all();
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.open();
    }
}
