//! The app lock page and the lock state machine of one built core: what a change on the page does
//! to the app it is made in (#595, #429).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gatuno_app::config::Config;
use gatuno_app::lock_state::{LockEnabled, LockStatus};
use gatuno_device::{
    AppState, BiometricPrompt, CanAuthenticate, CredentialFallback, ElapsedRealtime, Lifecycle,
    PromptOutcome, PromptShowing, StartValues,
};
use gatuno_preferences::{DeviceCredential, LockChoices, LockMode, LockState, LockValues};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use tempfile::TempDir;
use tokio::sync::{mpsc, oneshot};

use super::{background, config_under};
use crate::app_lock::{AppLockChangeError, AppLockPage};
use crate::start::{Started, Steps, start};

/// Longer than any passing test takes.
const LIMIT: Duration = Duration::from_secs(20);

type Changed = Result<(), AppLockChangeError>;

/// The secrets in memory. The fakes of `testkit` are for a `tests/` directory only.
#[derive(Debug, Default)]
struct Store(Mutex<HashMap<String, Vec<u8>>>);

fn key(address: &SecretId) -> String {
    format!("{}/{}", address.owner.as_str(), address.name.as_str())
}

impl Store {
    fn with<T>(&self, action: impl FnOnce(&mut HashMap<String, Vec<u8>>) -> T) -> T {
        action(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl SecretStore for Store {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        let found = self.with(|held| held.get(&key(address)).cloned());
        Ok(found.map(Secret::new))
    }
    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        self.with(|held| held.insert(key(address), value.expose().to_vec()));
        Ok(())
    }
    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        self.with(|held| held.remove(&key(address)));
        Ok(())
    }
    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        let of_owner = format!("{}/", owner.as_str());
        self.with(|held| held.retain(|name, _| !name.starts_with(&of_owner)));
        Ok(())
    }
}

type Answer = oneshot::Receiver<PromptOutcome>;

/// A prompt that ends as the test says, in the order of the calls.
#[derive(Debug)]
struct Prompt {
    script: mpsc::UnboundedSender<Answer>,
    answers: tokio::sync::Mutex<mpsc::UnboundedReceiver<Answer>>,
    calls: Mutex<Vec<CredentialFallback>>,
}

impl Default for Prompt {
    fn default() -> Self {
        let (script, answers) = mpsc::unbounded_channel();
        Self {
            script,
            answers: tokio::sync::Mutex::new(answers),
            calls: Mutex::default(),
        }
    }
}

impl Prompt {
    /// The next prompt stays open until the sender says how it ends.
    fn pending(&self) -> oneshot::Sender<PromptOutcome> {
        let (ends, answer) = oneshot::channel();
        self.script.send(answer).unwrap();
        ends
    }

    fn passes(&self) {
        self.pending().send(PromptOutcome::Success).unwrap();
    }

    fn calls(&self) -> Vec<CredentialFallback> {
        let calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        calls.clone()
    }
}

#[async_trait::async_trait]
impl BiometricPrompt for Prompt {
    async fn prompt(&self, fallback: CredentialFallback) -> PromptOutcome {
        let calls = self.calls.lock();
        calls.unwrap_or_else(PoisonError::into_inner).push(fallback);
        let answer = self.answers.lock().await.recv().await.unwrap();
        answer.await.unwrap()
    }
}

struct Rig {
    prompt: Arc<Prompt>,
    page: Arc<AppLockPage>,
    started: Started,
    _directory: TempDir,
}

/// A core with the lock off and the app in front.
fn rig() -> Rig {
    let directory = TempDir::new().unwrap();
    let prompt = Arc::new(Prompt::default());
    let front = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(1),
        },
        can_authenticate: CanAuthenticate::BiometricEnrolled,
        ..background()
    };
    let config = Config {
        secret_store: Arc::new(Store::default()),
        biometric_prompt: prompt.clone(),
        device_start: front,
        ..config_under(&directory)
    };
    let started = start(config, &Steps::real()).unwrap();
    let page = started.crates.features.app_lock.open_page().unwrap();
    Rig {
        prompt,
        page,
        started,
        _directory: directory,
    }
}

fn eventually(what: &str, condition: impl Fn() -> bool) {
    let since = Instant::now();
    while !condition() {
        assert!(since.elapsed() < LIMIT, "never: {what}");
        std::thread::sleep(Duration::from_millis(2));
    }
}

impl Rig {
    fn turn(&self, mode: LockMode) -> Changed {
        self.prompt.passes();
        self.started.runtime.block_on(self.page.set_lock(mode))
    }

    fn status(&self) -> LockStatus {
        self.started.crates.app.lock().status().current()
    }

    fn enabled(&self) -> LockEnabled {
        self.started.crates.app.lock().enabled().current()
    }

    fn stored(&self) -> LockState {
        let settings = self.started.crates.domains.preferences.settings();
        settings.lock().get().state()
    }

    fn moves_to(&self, state: AppState, seconds: u64) {
        let device = &self.started.crates.capabilities.device;
        device.set_lifecycle(state, ElapsedRealtime::new(Duration::from_secs(seconds)));
    }

    /// Away for longer than the grace period and back, with each change handled.
    fn is_away(&self) {
        let device = self.started.crates.capabilities.device.inner();
        self.moves_to(AppState::Background, 10);
        // Each change is handled by itself once the watch of the lock machine has seen it.
        std::thread::sleep(Duration::from_millis(50));
        self.moves_to(AppState::Foreground, 100);
        assert_eq!(device.lifecycle().current().state, AppState::Foreground);
    }

    fn showing(&self) -> bool {
        let device = self.started.crates.capabilities.device.inner();
        device.prompt_showing().current() == PromptShowing::Showing
    }
}

/// The window is secured by the switch, so it is at once; the cover comes at the next return.
#[test]
fn a_lock_turned_on_is_on_at_once_and_covers_only_after_a_return() {
    let rig = rig();
    assert_eq!(rig.turn(LockMode::Enabled), Ok(()));
    eventually("on", || rig.enabled() == LockEnabled::Enabled);
    // Time for a cover that should not come.
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(rig.status(), LockStatus::Unlocked);

    let open = rig.prompt.pending();
    rig.is_away();
    eventually("locked", || rig.status() == LockStatus::Locked);
    eventually("asked", || rig.showing());
    let off = rig.page.set_lock(LockMode::Disabled);
    let ignored = rig.started.runtime.block_on(off);
    assert_eq!(ignored, Err(AppLockChangeError::Ignored));
    open.send(PromptOutcome::Success).unwrap();
    eventually("open", || rig.status() == LockStatus::Unlocked);
    eventually("gate free", || !rig.showing());
    assert_eq!(rig.enabled(), LockEnabled::Enabled);

    assert_eq!(rig.turn(LockMode::Disabled), Ok(()));
    eventually("off", || rig.enabled() == LockEnabled::Disabled);
    assert_eq!(rig.status(), LockStatus::Unlocked);
}

/// The prompt of the change outlives time away that locks the app. The cover takes its success, for
/// the person is there, and the change does not: the lock stays on.
#[test]
fn a_prompt_to_turn_the_lock_off_that_ends_after_a_return_only_unlocks() {
    let rig = rig();
    assert_eq!(rig.turn(LockMode::Enabled), Ok(()));
    let open = rig.prompt.pending();
    let page = Arc::clone(&rig.page);
    let change = async move { page.set_lock(LockMode::Disabled).await };
    let change = rig.started.runtime.spawn(change);
    eventually("asked", || rig.showing());
    rig.is_away();
    eventually("locked", || rig.status() == LockStatus::Locked);
    let device = rig.started.crates.capabilities.device.inner();
    eventually("joined", || device.prompt_joiners().current() == 1);
    open.send(PromptOutcome::Success).unwrap();
    let changed = rig.started.runtime.block_on(change).unwrap();
    assert_eq!(changed, Err(AppLockChangeError::NotProved));
    eventually("open", || rig.status() == LockStatus::Unlocked);
    assert_eq!(rig.stored(), LockState::Enabled);
    assert_eq!(rig.enabled(), LockEnabled::Enabled);
    let asked = [CredentialFallback::Allowed, CredentialFallback::Allowed];
    assert_eq!(rig.prompt.calls(), asked);
}

/// The reset of a lock that took a biometric alone: both the notice and the page say it, each
/// until its own command.
#[test]
fn the_notice_is_answered_and_the_page_says_it_was_shown() {
    let rig = rig();
    let settings = rig.started.crates.domains.preferences.settings();
    settings
        .set_device_credential(DeviceCredential::Denied)
        .unwrap();
    let off = LockValues {
        mode: LockMode::Disabled,
        grace_seconds: 60,
        credential: DeviceCredential::Allowed,
    };
    settings.recover(off).unwrap();
    let app_lock = &rig.started.crates.features.app_lock;

    app_lock.answer_choices().unwrap();
    assert_eq!(settings.lock_notice().get(), LockChoices::Kept);
    assert_eq!(rig.page.state().unwrap().choices, LockChoices::Replaced);

    rig.page.told_choices().unwrap();
    eventually("told", || {
        settings.lock_choices().get() == LockChoices::Kept
    });
}
