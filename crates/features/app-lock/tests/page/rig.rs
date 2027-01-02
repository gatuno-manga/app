//! What the tests share.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "a fixture of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_app_lock::domain::{Change, ChangeError, DeviceCredential, LockMode};
use gatuno_app_lock::{AppLock, Page, Wiring};
use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_device::{
    AppState, BiometricPrompt, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind,
    PromptShowing, StartValues, Watch,
};
use gatuno_preferences::{LockSnapshot, LockValues, Settings, open};
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, block_on};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Handle;

/// The lock switch on.
pub const LOCK_ON: LockMode = LockMode::Enabled;
/// The lock switch off.
pub const LOCK_OFF: LockMode = LockMode::Disabled;
/// The id of a user.
pub const ANA: &str = "123e4567-e89b-12d3-a456-426614174000";

/// Long enough for a loaded machine; a passing test never waits for it.
pub const LIMIT: Duration = Duration::from_secs(20);

/// A lock that is on, with the screen lock accepted.
pub const LOCKED: LockValues = LockValues {
    mode: LOCK_ON,
    grace_seconds: 60,
    credential: DeviceCredential::Allowed,
};

/// A lock that is off, with the screen lock accepted.
pub const OPEN: LockValues = LockValues {
    mode: LOCK_OFF,
    ..LOCKED
};

/// A lock that is on and takes a biometric alone.
pub const BIOMETRIC_ONLY: LockValues = LockValues {
    credential: DeviceCredential::Denied,
    ..LOCKED
};

/// The feature over a scripted device.
#[derive(Debug)]
pub struct Rig {
    /// The scripted prompt.
    pub port: Arc<FakeBiometricPrompt>,
    /// The device, whose values a test sets as the shell does.
    pub device: Arc<Device>,
    /// Where the lock values are kept.
    pub secrets: Arc<FakeSecretStore>,
    /// The lock values.
    pub settings: Arc<Settings>,
    /// Who is signed in.
    pub session: Arc<Session>,
    /// The feature.
    pub lock: AppLock,
    /// Where the settings file is.
    pub directory: TempDir,
}

/// Runs a test on a runtime of its own, in time.
pub fn run<T>(test: impl Future<Output = T>) -> T {
    let timed = async { tokio::time::timeout(LIMIT, test).await };
    block_on(timed).expect("runtime").expect("in time")
}

impl Rig {
    /// A signed-out app in front, on a device with a biometric, with `values` stored.
    pub fn with(values: LockValues) -> Self {
        let secrets = Arc::new(FakeSecretStore::new());
        let store: Arc<dyn SecretStore> = secrets.clone();
        Self::over(values, secrets, &store)
    }

    /// [`Rig::with`], whose values are kept through `store`, a wrapper of `secrets`.
    pub fn over(
        values: LockValues,
        secrets: Arc<FakeSecretStore>,
        store: &Arc<dyn SecretStore>,
    ) -> Self {
        let directory = TempDir::new().expect("directory");
        let settings = open(directory.path().join("settings.json"), Arc::clone(store));
        settings.recover(values).expect("stored");
        let settings = Arc::new(settings);
        let port = Arc::new(FakeBiometricPrompt::new());
        let shell: Arc<dyn BiometricPrompt> = port.clone();
        let device = Arc::new(Device::with_port(shell, start()));
        let session = Arc::new(signed_out());
        let lock = AppLock::build(Wiring {
            preferences: Arc::clone(&settings),
            device: Arc::clone(&device),
            session: Arc::clone(&session),
            runtime: Handle::current(),
        });
        Self {
            port,
            device,
            secrets,
            settings,
            session,
            lock,
            directory,
        }
    }

    /// Signs `user` in.
    pub fn sign_in(&self, user: &str) {
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let payload = json!({"sub": user, "roles": ["user"], "exp": u64::MAX});
        let access = format!("{}.{}.sig", part(&json!({"alg": "none"})), part(&payload));
        let held = Credentials::new(origin(), Token::new(access), Token::new("refresh"));
        self.session.store_sign_in(held).expect("stored");
    }

    /// The values in memory.
    pub fn values(&self) -> LockSnapshot {
        self.settings.lock().get()
    }

    /// The values a new process reads.
    pub fn stored(&self) -> LockSnapshot {
        let path = self.directory.path().join("settings.json");
        open(path, self.secrets.clone()).lock().get()
    }

    /// The app moves to `state`, `seconds` after the boot.
    pub fn moves_to(&self, state: AppState, seconds: u64) {
        let elapsed = ElapsedRealtime::new(Duration::from_secs(seconds));
        self.device.set_lifecycle(state, elapsed);
    }

    /// Waits until a prompt shows, or shows no more.
    pub async fn until(&self, wanted: PromptShowing) {
        reaches(self.device.prompt_showing(), wanted).await;
    }

    /// Does `meanwhile` once a prompt shows.
    pub async fn once_showing(&self, meanwhile: impl FnOnce()) {
        self.until(PromptShowing::Showing).await;
        meanwhile();
    }

    /// Asks for `change`, does `meanwhile` while its prompt shows, and answers how it ended.
    pub async fn change_while(
        &self,
        (page, change): (&Page, Change),
        meanwhile: impl FnOnce(),
    ) -> Option<ChangeError> {
        let during = self.once_showing(meanwhile);
        tokio::join!(page.change(change), during).0.err()
    }
}

async fn reaches(mut showing: Watch<PromptShowing>, wanted: PromptShowing) {
    while showing.current() != wanted {
        showing.changed().await;
    }
}

fn origin() -> ServerOrigin {
    let address = ServerAddress::new("https://gatuno.example").expect("address");
    address.origin().clone()
}

fn signed_out() -> Session {
    let secrets = Arc::new(FakeSecretStore::new());
    Session::with_auth_state(secrets, origin(), &TestAuth::SignedOut).expect("session")
}

const fn start() -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::BiometricEnrolled,
    }
}
