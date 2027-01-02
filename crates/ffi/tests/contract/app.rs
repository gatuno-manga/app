//! One run of the app over the real api, wired as `Core` wires it.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gatuno_account::{Account, Wiring as AccountWiring};
use gatuno_authentication::domain::{SignInInput, SignInOutcome, SignUpInput, SignUpOutcome};
use gatuno_authentication::{Authentication, Wiring as AuthenticationWiring};
use gatuno_book_requests::{BookRequests, Wiring as RequestsWiring};
use gatuno_content::{Content, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, ServerAddress};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_downloads::Downloads;
use gatuno_ffi::refresh_port::{LateRefreshPort, SystemClock};
use gatuno_http::{Config, Http};
use gatuno_images::{Directories, Images};
use gatuno_preferences::{SensitiveContent, Settings};
use gatuno_progress::Progress;
use gatuno_session::{Session, SessionWiring, TestAuth};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, in_memory_store};
use tempfile::TempDir;
use tokio::runtime::{Handle, Runtime};
use tokio::sync::watch;

/// The book everybody may read, with chapters of every kind.
pub const BOOK: &str = "0199aaaa-0000-7000-8000-000000000001";
/// A book only some users may see.
pub const CLOSED: &str = "0199aaaa-0000-7000-8000-000000000002";
/// Takes every rule of the api for one.
pub const PASSWORD: &str = "MyP@ssw0rd";
/// Only reached when the api does not answer.
const LIMIT: Duration = Duration::from_secs(40);

/// A variable `tool/contract/run.sh` sets.
pub fn given(name: &str) -> String {
    std::env::var(name).expect("run this with `just contract-test`")
}

/// The address of the api.
pub fn address() -> ServerAddress {
    ServerAddress::new(&given("CONTRACT_API")).expect("address")
}

/// The id of a book.
pub fn book(text: &str) -> BookId {
    BookId::new(text).expect("id")
}

/// The chapter `number` of the seed.
pub fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("01991111-0000-7000-8000-{number:012}")).expect("id")
}

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| Runtime::new().expect("runtime"))
}

/// Runs a test on the runtime the shared app lives on.
pub fn run<T>(test: impl Future<Output = T>) -> T {
    runtime().block_on(test)
}

/// The objects of the app.
#[derive(Debug)]
pub struct App {
    /// The session.
    pub session: Arc<Session>,
    /// The client.
    pub http: Arc<Http>,
    /// The store.
    pub database: Arc<Database>,
    /// The settings.
    pub settings: Arc<Settings>,
    /// The covers, the pages and the other images.
    pub images: Arc<Images>,
    /// The books and the chapters.
    pub content: Arc<Content>,
    /// The profile.
    pub account: Arc<Account>,
    /// The book requests.
    pub requests: BookRequests,
    /// The sign-in and the second factor.
    pub authentication: Authentication,
    /// The device.
    pub device: Arc<Device>,
    /// Where the files of this install are.
    pub directory: TempDir,
}

/// A session that renews its access token before it runs out, as in the running app.
fn awake(port: &Arc<LateRefreshPort>) -> Session {
    let wiring = SessionWiring {
        port: Arc::<LateRefreshPort>::clone(port),
        clock: Arc::new(SystemClock),
    };
    let secrets = Arc::new(FakeSecretStore::new());
    Session::build(secrets, wiring, &Handle::current()).expect("session")
}

/// A session that renews nothing on its own, as of an app that was suspended.
fn asleep() -> Session {
    let (secrets, origin) = (Arc::new(FakeSecretStore::new()), address().origin().clone());
    Session::with_auth_state(secrets, origin, &TestAuth::SignedOut).expect("session")
}

fn client_of(session: Session, device: &str) -> (Arc<Session>, Arc<Http>) {
    let session = Arc::new(session);
    let config = Config::new(Arc::clone(&session), Some(address()), device);
    let http = Http::build(config).expect("client");
    (session, Arc::new(http))
}

fn store() -> Arc<Database> {
    let sets = [
        Images::set(),
        Account::set(),
        Content::set(),
        Progress::set(),
        Downloads::set(),
        BookRequests::set(),
    ];
    Arc::new(in_memory_store(&sets).expect("store"))
}

fn settings_in(directory: &TempDir) -> Arc<Settings> {
    let file = directory.path().join("settings.json");
    let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    let shown = settings.set_sensitive_content(SensitiveContent::Shown);
    shown.expect("setting");
    Arc::new(settings)
}

fn device() -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Unmetered,
        can_authenticate: CanAuthenticate::Nothing,
    };
    Arc::new(Device::build(Arc::new(FakeBiometricPrompt::new()), start))
}

/// What the domains are built over.
struct Base {
    session: Arc<Session>,
    http: Arc<Http>,
    database: Arc<Database>,
    settings: Arc<Settings>,
}

impl Base {
    fn content(&self) -> Arc<Content> {
        Arc::new(Content::build(ContentWiring {
            database: Arc::clone(&self.database),
            session: Arc::clone(&self.session),
            http: Arc::clone(&self.http),
            settings: Arc::clone(&self.settings),
        }))
    }

    fn account(&self) -> Arc<Account> {
        let wiring = AccountWiring {
            database: Arc::clone(&self.database),
            session: Arc::clone(&self.session),
            http: Arc::clone(&self.http),
        };
        Arc::new(Account::build(wiring, &Handle::current()))
    }

    fn requests(&self) -> BookRequests {
        BookRequests::build(RequestsWiring {
            database: Arc::clone(&self.database),
            session: Arc::clone(&self.session),
            http: Arc::clone(&self.http),
            runtime: Handle::current(),
        })
    }

    fn authentication(&self) -> Authentication {
        Authentication::build(AuthenticationWiring {
            session: Arc::clone(&self.session),
            http: Arc::clone(&self.http),
            runtime: Handle::current(),
        })
    }

    fn images(&self, directory: &TempDir) -> Arc<Images> {
        let directories = Directories {
            covers: directory.path().join("covers"),
            pages: directory.path().join("pages"),
        };
        let (database, http) = (Arc::clone(&self.database), Arc::clone(&self.http));
        Arc::new(Images::build(directories, database, http))
    }
}

impl App {
    /// A new install on the device `device`, with nobody signed in.
    pub fn on(device_id: &str) -> Self {
        let port = Arc::new(LateRefreshPort::default());
        let parts = client_of(awake(&port), device_id);
        port.fill(parts.1.refresh_port());
        Self::over(parts)
    }

    /// [`App::on`] whose access token runs out, as while the app is suspended.
    pub fn asleep(device_id: &str) -> Self {
        Self::over(client_of(asleep(), device_id))
    }

    fn over((session, http): (Arc<Session>, Arc<Http>)) -> Self {
        let directory = tempfile::tempdir().expect("directory");
        let base = Base {
            session,
            http,
            database: store(),
            settings: settings_in(&directory),
        };
        Self {
            images: base.images(&directory),
            content: base.content(),
            account: base.account(),
            requests: base.requests(),
            authentication: base.authentication(),
            device: device(),
            session: base.session,
            http: base.http,
            database: base.database,
            settings: base.settings,
            directory,
        }
    }

    /// Creates the account of `email` and signs it in.
    pub async fn sign_up(&self, email: &str) {
        let screen = self.authentication.open_sign_up();
        screen.submit(SignUpInput {
            email: email.to_owned(),
            password: PASSWORD.to_owned(),
            confirmation: PASSWORD.to_owned(),
        });
        let ended = until(screen.watch(), |state| state.outcome.is_some()).await;
        assert_eq!(ended.outcome, Some(SignUpOutcome::SignedIn));
    }

    /// Signs in with `(email, password)` and says how it ended.
    pub async fn sign_in(&self, (email, password): (&str, &str)) -> SignInOutcome {
        let screen = self.authentication.open_sign_in();
        screen.submit(SignInInput {
            email: email.to_owned(),
            password: password.to_owned(),
        });
        let ended = until(screen.watch(), |state| state.outcome.is_some()).await;
        ended.outcome.expect("outcome")
    }
}

/// The account of this run, new each time.
pub fn email() -> &'static str {
    static EMAIL: OnceLock<String> = OnceLock::new();
    EMAIL.get_or_init(|| format!("reader-{}@example.com", std::process::id()))
}

/// The app with the account of this run signed in. Its access token runs out every 20 seconds, so
/// the calls are made with refreshed ones too.
pub async fn signed_in() -> &'static App {
    static APP: tokio::sync::OnceCell<App> = tokio::sync::OnceCell::const_new();
    APP.get_or_init(async || {
        let app = App::on("contract-reader");
        app.sign_up(email()).await;
        app
    })
    .await
}

/// Waits until a watched state is as `wanted` says, and gives it.
pub async fn until<T: Clone + Send + Sync>(
    mut state: watch::Receiver<T>,
    wanted: impl FnMut(&T) -> bool + Send,
) -> T {
    let found = tokio::time::timeout(LIMIT, state.wait_for(wanted)).await;
    found.expect("in time").expect("open").clone()
}
