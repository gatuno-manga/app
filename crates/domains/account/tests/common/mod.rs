//! What the tests of the crate share: the account object over the real `gatuno-http` and
//! `gatuno-session`, on `HttpMock`, the fake secret store and the in-memory store.

use std::future::Future;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use gatuno_account::{Account, Profile, ProfileState, Timestamp, Wiring};
use gatuno_core::{ServerAddress, UserId};
use gatuno_http::{Config, Http};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::rusqlite::Connection;
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, MockBuilder, Request, Respond, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, in_memory_store};
use serde_json::{Value, json};
use tokio::runtime::Handle;

/// Only reached when the code under test is broken: a wait that never ends becomes a failure.
pub const LIMIT: Duration = Duration::from_secs(30);

/// The first user.
pub const ANA: &str = "123e4567-e89b-12d3-a456-426614174000";
/// The second user.
pub const BRUNO: &str = "223e4567-e89b-12d3-a456-426614174000";
/// An access token that names [`ANA`].
pub const ANA_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
/// An access token that names [`BRUNO`].
pub const BRUNO_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";

/// The route of the profile.
pub const PROFILE: &str = "/users/me";
/// The route of the avatar upload.
pub const AVATAR: &str = "/users/me/avatar";
/// The route of the banner upload.
pub const BANNER: &str = "/users/me/banner";

/// The avatar of [`ana`].
pub const AVATAR_URL: &str = "https://cdn.example/ana.png";

/// The profile of [`ANA`], with every field the endpoint gives (`USER-C15`).
///
/// # Panics
/// Never: the id is a constant.
#[must_use]
pub fn ana() -> Profile {
    Profile {
        user_id: UserId::new(ANA).expect("id"),
        email: "ana.lima@example.com".to_owned(),
        name: Some("Ana Lima".to_owned()),
        username: Some("ana".to_owned()),
        avatar_url: Some(AVATAR_URL.to_owned()),
        banner_url: Some("https://cdn.example/ana-banner.webp".to_owned()),
        roles: vec!["admin".to_owned(), "user".to_owned()],
        max_sensitive_content_weight: 4,
        ban: None,
        created_at: Some(Timestamp::new("2024-05-06T07:08:09.000Z")),
        updated_at: Some(Timestamp::new("2025-06-07T08:09:10.000Z")),
    }
}

/// [`ana`] as the server sends it.
///
/// It is the body of `UsersController.getCurrentUser` of the api, in the envelope of `DataEnvelopeInterceptor`, with the fields `toUserProfile` writes
/// (`users/application/mappers/user-resources.mapper.ts`) and `roles` as the `Role` entities
/// the api loads. Read from gatuno-manga/api at 1bddf0d48a1db8288c8bfcd128ac03ac799d8cee.
#[must_use]
pub fn ana_json() -> Value {
    json!({"data": {
        "id": ANA,
        "userName": "ana",
        "name": "Ana Lima",
        "email": "ana.lima@example.com",
        "roles": [
            {"id": "5f1c1c52-0000-4000-8000-000000000001", "name": "admin",
             "maxWeightSensitiveContent": 4},
            {"id": "5f1c1c52-0000-4000-8000-000000000002", "name": "user",
             "maxWeightSensitiveContent": 0},
        ],
        "permissions": ["profile:view", "profile:manage"],
        "maxWeightSensitiveContent": 4,
        "profileImagePath": "ana.png",
        "profileImageMetadata": {"width": 64, "height": 64},
        "profileImageUrl": AVATAR_URL,
        "profileBannerPath": "ana-banner.webp",
        "profileBannerMetadata": null,
        "profileBannerUrl": "https://cdn.example/ana-banner.webp",
        "preferredLanguage": "pt-BR",
        "contentLanguages": ["pt-BR", "en"],
        "preferences": {},
        "createdAt": "2024-05-06T07:08:09.000Z",
        "updatedAt": "2025-06-07T08:09:10.000Z",
    }, "meta": null, "links": null})
}

/// [`ana`] with another avatar.
#[must_use]
pub fn ana_with_avatar(url: &str) -> Profile {
    Profile {
        avatar_url: Some(url.to_owned()),
        ..ana()
    }
}

/// [`ana_json`] with another avatar.
#[must_use]
pub fn ana_json_with_avatar(url: &str) -> Value {
    let mut body = ana_json();
    body["data"]["profileImageUrl"] = json!(url);
    body
}

/// A 200 answer with a JSON body.
#[must_use]
pub fn taken(body: &Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The state of a signed-in user with what is known of their profile.
///
/// # Panics
/// When `user` is not an id, which fails the test.
#[must_use]
pub fn signed_in(user: &str, profile: Option<Profile>) -> ProfileState {
    ProfileState::of(Some(UserId::new(user).expect("id")), profile)
}

/// The account object of a test, with what it is built over.
#[derive(Debug)]
pub struct Rig {
    /// The server.
    pub api: HttpMock,
    /// The session of the account object.
    pub session: Arc<Session>,
    /// The store.
    pub database: Arc<Database>,
    /// The object under test.
    pub account: Account,
}

/// A session on `server` and the client over it, as a start of the app builds them. With a
/// token the user is signed in.
///
/// # Panics
/// When a fixture cannot be set up, which fails the test.
#[must_use]
pub fn parts(server: &str, token: Option<&str>) -> (Arc<Session>, Arc<Http>) {
    let address = ServerAddress::new(server).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let origin = address.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    if let Some(text) = token {
        sign_in(&session, server, text);
    }
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    (session, Arc::new(Http::build(config).expect("client")))
}

/// The session and the account object of a start of the app on `server`, over `database`.
/// With a token the user is signed in before the account object is built.
#[must_use]
pub fn started(
    server: &str,
    database: &Arc<Database>,
    token: Option<&str>,
) -> (Arc<Session>, Account) {
    let (session, http) = parts(server, token);
    let wiring = Wiring {
        database: Arc::clone(database),
        session: Arc::clone(&session),
        http,
    };
    (session, Account::build(wiring, &Handle::current()))
}

/// Signs the user of `token` in on a session of `server`.
///
/// # Panics
/// When the session refuses, which fails the test.
pub fn sign_in(session: &Session, server: &str, token: &str) {
    let address = ServerAddress::new(server).expect("address");
    let origin = address.origin().clone();
    let held = Credentials::new(origin, Token::new(token), Token::new("refresh"));
    session.store_sign_in(held).expect("signed in");
}

/// An empty in-memory store with the set of the crate.
///
/// # Panics
/// When the set does not migrate, which fails the test.
#[must_use]
pub fn store() -> Arc<Database> {
    Arc::new(in_memory_store(&[Account::set()]).expect("store"))
}

/// A server that answers the health probe. A test mounts its routes on it before it starts a
/// [`Rig`], so that the fetch of the start finds them.
pub async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    serve(&api, get("/health/liveness"), ResponseTemplate::new(200)).await;
    api
}

impl Rig {
    /// The account object of a start of the app on `api`, with an empty store.
    #[must_use]
    pub fn on(api: HttpMock, token: Option<&str>) -> Self {
        let database = store();
        let (session, account) = started(&api.uri(), &database, token);
        Self {
            api,
            session,
            database,
            account,
        }
    }

    /// Signs a user in on the session of the rig.
    pub fn sign_in(&self, token: &str) {
        sign_in(&self.session, &self.api.uri(), token);
    }

    /// A second start of the app on the same server and store.
    #[must_use]
    pub fn restarted(&self, token: Option<&str>) -> (Arc<Session>, Account) {
        started(&self.api.uri(), &self.database, token)
    }

    /// The requests the server got for `route` with `verb`.
    pub async fn requests(&self, verb: &str, route: &str) -> Vec<Request> {
        let mut seen = self.api.requests_to(route).await;
        seen.retain(|request| request.method.as_str() == verb);
        seen
    }

    /// How many requests the server got that are not a `GET`.
    pub async fn writes(&self) -> usize {
        let seen = self.api.requests_without_probe().await;
        seen.iter()
            .filter(|request| request.method.as_str() != "GET")
            .count()
    }

    /// The user and the avatar of each cached profile row.
    #[must_use]
    pub fn rows(&self) -> Vec<(String, Option<String>)> {
        rows(&self.database)
    }
}

/// The user and the avatar of each cached profile row of `database`.
///
/// # Panics
/// When the table cannot be read, which fails the test.
#[must_use]
pub fn rows(database: &Database) -> Vec<(String, Option<String>)> {
    let connection = database.connection();
    let found = rows_of(&connection);
    drop(connection);
    found
}

fn rows_of(connection: &Connection) -> Vec<(String, Option<String>)> {
    let mut statement = connection
        .prepare("SELECT user_id, avatar_url FROM account_profile")
        .expect("statement");
    let found = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .expect("rows");
    found.map(|row| row.expect("row")).collect()
}

/// A `GET` of `route`.
#[must_use]
pub fn get(route: &str) -> MockBuilder {
    Mock::given(method("GET")).and(path(route))
}

/// A `PATCH` of `route`.
#[must_use]
pub fn patch(route: &str) -> MockBuilder {
    Mock::given(method("PATCH")).and(path(route))
}

/// Mounts an answer for the requests of `route`.
pub async fn serve(api: &HttpMock, route: MockBuilder, answer: impl Respond + 'static) {
    route.respond_with(answer).mount(api.server()).await;
}

/// Mounts an answer for the requests of `route` that is given once; later requests reach the
/// mocks mounted after it.
pub async fn serve_once(api: &HttpMock, route: MockBuilder, answer: ResponseTemplate) {
    let once = route.respond_with(answer).up_to_n_times(1);
    once.mount(api.server()).await;
}

/// Waits until the account object shows `wanted`. `false` when it never does.
pub async fn shows(account: &Account, wanted: &ProfileState) -> bool {
    let mut watch = account.profile();
    let mut current = Some(watch.current());
    while current.as_ref().is_some_and(|state| state != wanted) {
        current = within(watch.changed()).await.flatten();
    }
    current.is_some()
}

/// The answer of `wait`, or `None` when it takes longer than [`LIMIT`].
pub async fn within<T>(wait: impl Future<Output = T>) -> Option<T> {
    tokio::time::timeout(LIMIT, wait).await.ok()
}

/// An answer the test holds back: the server waits in it until the test opens the gate.
#[derive(Debug)]
pub struct Held {
    answer: ResponseTemplate,
    arrived: Mutex<Sender<()>>,
    gate: Arc<(Mutex<Gate>, Condvar)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gate {
    Shut,
    Open,
}

/// The test's side of a [`Held`] answer.
#[derive(Debug)]
pub struct Hold {
    arrived: Receiver<()>,
    gate: Arc<(Mutex<Gate>, Condvar)>,
}

/// An answer that is held back, and the handle that tells when a request waits for it and
/// lets it go.
#[must_use]
pub fn held(answer: ResponseTemplate) -> (Held, Hold) {
    let (told, arrived) = channel();
    let gate = Arc::new((Mutex::new(Gate::Shut), Condvar::new()));
    let held = Held {
        answer,
        arrived: Mutex::new(told),
        gate: Arc::clone(&gate),
    };
    (held, Hold { arrived, gate })
}

/// Blocks the server until the test opens the gate. The limit only ends a test that never does.
fn wait_until_open(gate: &(Mutex<Gate>, Condvar)) {
    let (state, opened) = gate;
    let shut = state.lock().unwrap_or_else(PoisonError::into_inner);
    drop(opened.wait_timeout_while(shut, LIMIT, |gate| *gate == Gate::Shut));
}

fn wait_for_a_request(hold: Hold) -> (Hold, bool) {
    let came = hold.arrived.recv_timeout(LIMIT).is_ok();
    (hold, came)
}

impl Respond for Held {
    fn respond(&self, _request: &Request) -> ResponseTemplate {
        let told = self.arrived.lock().unwrap_or_else(PoisonError::into_inner);
        told.send(()).ok();
        drop(told);
        wait_until_open(&self.gate);
        self.answer.clone()
    }
}

impl Hold {
    /// Waits until a request is held. `false` when none comes.
    ///
    /// # Panics
    /// When the wait itself fails, which fails the test.
    pub async fn arrived(self) -> (Self, bool) {
        let waiting = tokio::task::spawn_blocking(move || wait_for_a_request(self));
        waiting.await.expect("the wait ran")
    }

    /// Lets the held request and every later one be answered.
    pub fn open(&self) {
        let (state, opened) = &*self.gate;
        *state.lock().unwrap_or_else(PoisonError::into_inner) = Gate::Open;
        opened.notify_all();
    }
}

/// The address of a port nothing listens on.
///
/// The socket is leaked so that it stays bound for the life of the process: dropping it would
/// let a parallel test be given the port, and the "closed" server would answer (#687, #748).
///
/// # Panics
/// When no port can be bound, which fails the test.
#[must_use]
pub fn closed_port() -> String {
    let refused = Box::leak(Box::new(gatuno_testkit::RefusedPort::bind().expect("port")));
    refused.uri()
}
