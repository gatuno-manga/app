//! The settings object over real parts, a settings file that can be held or fail, and a server
//! that answers per user.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::collections::VecDeque;
use std::future::Future;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_account::{Account, Wiring as AccountWiring};
use gatuno_core::ServerAddress;
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_http::{Config, Http};
use gatuno_preferences::domain::{SettingsText, SettingsTextError};
use gatuno_preferences::{SecretProtected, Settings as Preferences, SettingsFile};
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_settings::domain::{Card, Known, State};
use gatuno_settings::{Screen, Settings, Wiring};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{header, method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{
    FakeBiometricPrompt, FakeSecretStore, HttpMock, RefusedPort, block_on, in_memory_store,
    recorded_with,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Handle;

/// Only reached when the code under test is broken.
pub const LIMIT: Duration = Duration::from_secs(20);
/// The first user.
pub const ANA: &str = "123e4567-e89b-12d3-a456-426614174000";
/// The second user.
pub const BRUNO: &str = "223e4567-e89b-12d3-a456-426614174000";

/// Runs a scenario on a runtime with a real clock, which the real client needs.
pub fn real<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

fn name_of(user: &str) -> &'static str {
    if user == ANA { "Ana" } else { "Bruno" }
}

/// The profile of `user`, as the api sends it.
///
/// It is `toUserProfile` of
/// `users/application/mappers/user-resources.mapper.ts` in the envelope of
/// `DataEnvelopeInterceptor`, gatuno-manga/api at f130d7f8a96dbf7e695bbe066117f31d1417029a.
fn profile_json(user: &str) -> Value {
    recorded_with(
        "profile",
        &json!({
            "id": user, "userName": name_of(user).to_lowercase(), "name": name_of(user),
            "email": format!("{}@example.com", name_of(user).to_lowercase()),
            "roles": [{"id": "5f1c1c52-0000-4000-8000-000000000002", "name": "user",
                       "maxWeightSensitiveContent": 0}],
            "permissions": [], "maxWeightSensitiveContent": 0,
            "profileImagePath": "a.png", "profileImageMetadata": null,
            "profileImageUrl": "https://cdn.example/a.png",
            "profileBannerPath": null, "profileBannerMetadata": null, "profileBannerUrl": null,
            "preferredLanguage": null, "contentLanguages": [], "preferences": {},
            "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
        }),
    )
    .expect("recorded")
}

/// The card of `user` once the profile is known.
pub fn known(user: &str) -> Card {
    Card::Known(Known {
        display_name: name_of(user).to_owned(),
        email: format!("{}@example.com", name_of(user).to_lowercase()),
        avatar_url: Some("https://cdn.example/a.png".to_owned()),
    })
}

/// The access token of `user`, as the session reads it.
fn token_of(user: &str) -> String {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let payload = json!({"sub": user, "roles": ["user"], "exp": u64::MAX});
    format!("{}.{}.sig", part(&json!({"alg": "none"})), part(&payload))
}

/// A server that answers the profile of `user`, and nobody else's.
pub async fn server_of(user: &str) -> HttpMock {
    let api = HttpMock::start().await;
    let bearer = format!("Bearer {}", token_of(user));
    let asked = Mock::given(method("GET")).and(path("/users/me"));
    let answer = ResponseTemplate::new(200).set_body_json(profile_json(user));
    let mock = asked.and(header("authorization", bearer.as_str()));
    mock.respond_with(answer).mount(api.server()).await;
    api
}

/// What a held write does once it is let go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It stores the text.
    Stores,
    /// It fails and stores nothing.
    Fails,
}

/// The way to a write that is held.
#[derive(Debug)]
pub struct Held {
    started: Receiver<()>,
    release: Sender<Outcome>,
}

impl Held {
    /// Waits until the write runs.
    pub fn runs(&self) {
        self.started.recv_timeout(LIMIT).expect("the write runs");
    }

    /// Lets the write end.
    pub fn end(&self, outcome: Outcome) {
        self.release.send(outcome).expect("the write waits");
    }
}

type Hold = (Sender<()>, Receiver<Outcome>);

/// The real settings file; the next writes are held as the test asks.
#[derive(Debug)]
struct HeldFile {
    inner: SettingsFile,
    holds: Mutex<VecDeque<Hold>>,
}

impl HeldFile {
    fn outcome(&self) -> Outcome {
        let mut holds = self.holds.lock().unwrap_or_else(PoisonError::into_inner);
        let hold = holds.pop_front();
        drop(holds);
        hold.map_or(Outcome::Stores, wait)
    }
}

fn wait((started, release): Hold) -> Outcome {
    // A test that has let the write go already may not listen any more.
    started.send(()).unwrap_or(());
    release.recv().expect("the test ends the write")
}

impl SettingsText for HeldFile {
    fn read(&self) -> Result<Option<String>, SettingsTextError> {
        self.inner.read()
    }

    fn write(&self, text: &str) -> Result<(), SettingsTextError> {
        match self.outcome() {
            Outcome::Stores => self.inner.write(text),
            Outcome::Fails => Err(SettingsTextError),
        }
    }

    fn set_aside(&self, text: &str) -> Result<(), SettingsTextError> {
        self.inner.set_aside(text)
    }
}

/// A start of the app.
#[derive(Debug)]
pub struct Rig {
    /// The session.
    pub session: Arc<Session>,
    /// The values of the app.
    pub preferences: Arc<Preferences>,
    /// The device.
    pub device: Arc<Device>,
    /// The store.
    pub database: Arc<Database>,
    /// The object under test.
    pub settings: Settings,
    /// The directory of the settings file.
    pub directory: TempDir,
    file: Arc<HeldFile>,
    server: ServerAddress,
}

impl Rig {
    /// A fresh device with a screen lock on `server`, with `user` signed in.
    pub fn on(server: &str, user: Option<&str>) -> Self {
        let directory = TempDir::new().expect("directory");
        Self::over(server, user, (Arc::new(FakeSecretStore::new()), directory))
    }

    /// [`Rig::on`] over `secrets`, with the settings file in `directory`.
    pub fn over(
        server: &str,
        user: Option<&str>,
        (secrets, directory): (Arc<dyn SecretStore>, TempDir),
    ) -> Self {
        let server = ServerAddress::new(server).expect("address");
        let session = session_of(&server, user, Arc::clone(&secrets));
        let file = Arc::new(HeldFile {
            inner: SettingsFile::new(directory.path().join("settings.json")),
            holds: Mutex::default(),
        });
        let text: Arc<dyn SettingsText> = file.clone();
        let mark = file.inner.lock_rewrite_path();
        let preferences = Preferences::new(text, Arc::new(SecretProtected::new(secrets, mark)));
        let database = Arc::new(in_memory_store(&[Account::set()]).expect("store"));
        let wiring = wiring(&server, &database, (&session, Arc::new(preferences)));
        Self {
            session,
            preferences: Arc::clone(&wiring.preferences),
            device: Arc::clone(&wiring.device),
            database,
            settings: Settings::build(wiring),
            directory,
            file,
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

    /// Holds a write of the settings file: the next one, or the one after those held already.
    pub fn hold(&self) -> Held {
        let (started, runs) = channel();
        let (release, released) = channel();
        let holds = self.file.holds.lock();
        holds
            .unwrap_or_else(PoisonError::into_inner)
            .push_back((started, released));
        Held {
            started: runs,
            release,
        }
    }

    /// The app moves to `state`, `seconds` after the boot.
    pub fn moves_to(&self, state: AppState, seconds: u64) {
        let elapsed = ElapsedRealtime::new(Duration::from_secs(seconds));
        self.device.set_lifecycle(state, elapsed);
    }
}

fn session_of(
    server: &ServerAddress,
    user: Option<&str>,
    secrets: Arc<dyn SecretStore>,
) -> Arc<Session> {
    let origin = server.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = session.expect("session");
    if let Some(user) = user {
        store_tokens(&session, server, user);
    }
    Arc::new(session)
}

fn wiring(
    server: &ServerAddress,
    database: &Arc<Database>,
    (session, preferences): (&Arc<Session>, Arc<Preferences>),
) -> Wiring {
    let config = Config::new(Arc::clone(session), Some(server.clone()), "device-1");
    let http = Arc::new(Http::build(config).expect("client"));
    let account = AccountWiring {
        database: Arc::clone(database),
        session: Arc::clone(session),
        http: Arc::clone(&http),
    };
    Wiring {
        preferences,
        account: Arc::new(Account::build(account, &Handle::current())),
        session: Arc::clone(session),
        device: Arc::new(device()),
        http,
        runtime: Handle::current(),
    }
}

fn device() -> Device {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Unmetered,
        can_authenticate: CanAuthenticate::BiometricEnrolled,
    };
    Device::with_port(Arc::new(FakeBiometricPrompt::new()), start)
}

fn store_tokens(session: &Session, server: &ServerAddress, user: &str) {
    let access = Token::new(token_of(user));
    let held = Credentials::new(server.origin().clone(), access, Token::new("refresh"));
    session.store_sign_in(held).expect("stored");
}

/// A start with no server that answers. The port is refused as long as it is held.
pub fn offline(user: Option<&str>) -> (RefusedPort, Rig) {
    let port = RefusedPort::bind().expect("port");
    let rig = Rig::on(&port.uri(), user);
    (port, rig)
}

/// The state once the stream of `screen` tells one that is `wanted`.
pub async fn until(screen: &Screen, wanted: impl Fn(&State) -> bool) -> State {
    let mut states = screen.watch();
    let found = tokio::time::timeout(LIMIT, states.wait_for(wanted))
        .await
        .expect("the state comes")
        .expect("the screen is alive");
    found.clone()
}
