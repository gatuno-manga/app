//! The lock state machine (#429): the real `gatuno-device` gate over the fake prompt port,
//! lifecycle changes with scripted boot times, and the real `gatuno-preferences` on a temporary
//! directory over the fake secret store. The reset runs a scripted stand-in of the sign-out
//! sequence (`sign_out.rs` and `sign_out_order.rs` test the sequence itself over the real crates).

#![cfg(test)]

use std::collections::VecDeque;
use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_app::bootstrap::Landing;
use gatuno_app::lock_state::{
    LockEnabled, LockMachine, LockStatus, Parts, ResetError, SignOutRun, UnlockAccepts, UnlockError,
};
use gatuno_app::navigation::{Cover, CoverBasis, Navigation, NavigationState, StartInputs, Watch};
use gatuno_app::sign_out::{Boxed, SignOutResult};
use gatuno_core::ServerOrigin;
use gatuno_device::{
    AppState, CanAuthenticate, CredentialFallback, Device, ElapsedRealtime, Lifecycle, NetworkKind,
    PromptOutcome, StartValues,
};
use gatuno_preferences::{
    DeviceCredential, LockChoices, LockMode, LockState, ProtectedRead, Settings, Unreadable,
};
use gatuno_session::{
    Clock, Owner, RefreshOutcome, RefreshPort, Secret, SecretId, SecretName, SecretStore, Session,
    TestAuth, TestWiring, Token,
};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, PendingPrompt, block_on_paused};
use tempfile::TempDir;
use tokio::runtime::Handle;
use tokio::time::{sleep, timeout};

const WAIT: Duration = Duration::from_secs(5);
const SETTLE: Duration = Duration::from_millis(150);

fn run(scenario: impl Future<Output = ()>) {
    block_on_paused(scenario).expect("runtime");
}

#[derive(Debug)]
struct Refusing;

#[async_trait::async_trait]
impl RefreshPort for Refusing {
    async fn refresh(&self, _: &ServerOrigin, _: &Token) -> RefreshOutcome {
        RefreshOutcome::Refused
    }
}

#[derive(Debug)]
struct Stopped;

impl Clock for Stopped {
    fn now_secs(&self) -> u64 {
        0
    }
}

/// The sign-out sequence, scripted: the results it answers in order, and how long each run takes.
#[derive(Debug, Default)]
struct ScriptedSignOut {
    results: Mutex<VecDeque<SignOutResult>>,
    runs: AtomicUsize,
    delay: Duration,
}

impl ScriptedSignOut {
    fn answering(results: &[SignOutResult], delay: Duration) -> Arc<Self> {
        Arc::new(Self {
            results: Mutex::new(results.iter().copied().collect()),
            runs: AtomicUsize::new(0),
            delay,
        })
    }

    fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }
}

impl ScriptedSignOut {
    async fn answer(&self) -> SignOutResult {
        sleep(self.delay).await;
        let next = self
            .results
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .pop_front();
        next.unwrap_or(SignOutResult::Cleared)
    }
}

impl SignOutRun for ScriptedSignOut {
    fn run(&self) -> Boxed<'_, SignOutResult> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        Box::pin(self.answer())
    }
}

/// What the lock values hold when the app starts.
#[derive(Clone, Copy)]
enum Stored {
    Off,
    Armed {
        grace: u32,
        credential: DeviceCredential,
    },
    KeyGone,
    /// The mode and the credential cannot be parsed; the grace period reads 120.
    OneReadable,
    /// The store fails the first reads, then answers.
    Transient {
        credential: DeviceCredential,
    },
}

const fn armed(grace: u32) -> Stored {
    Stored::Armed {
        grace,
        credential: DeviceCredential::Allowed,
    }
}

struct Rig {
    dir: TempDir,
    secrets: Arc<FakeSecretStore>,
    prompt: Arc<FakeBiometricPrompt>,
    device: Arc<Device>,
    settings: Arc<Settings>,
    sign_out: Arc<ScriptedSignOut>,
    machine: LockMachine,
    navigation: Navigation,
    _session: Arc<Session>,
}

fn put(store: &FakeSecretStore, name: &str, bytes: &[u8]) {
    let entry = SecretId::new(Owner::Preferences, SecretName::new(name).expect("name"));
    store
        .write(&entry, &Secret::new(bytes.to_vec()))
        .expect("written");
}

fn seed(secrets: &Arc<FakeSecretStore>, dir: &TempDir, stored: Stored) {
    let settings = gatuno_preferences::open(dir.path().join("settings.json"), secrets.clone());
    match stored {
        Stored::Off => settings.set_lock_mode(LockMode::Disabled).expect("off"),
        Stored::Armed { grace, credential } => seed_armed(&settings, grace, credential),
        Stored::KeyGone => {
            seed_armed(&settings, 60, DeviceCredential::Allowed);
            secrets.invalidate(Owner::Preferences);
        }
        Stored::OneReadable => {
            put(secrets, "lock_mode", &[0xff, 0xfe]);
            put(secrets, "lock_grace_seconds", b"120");
            put(secrets, "lock_device_credential", b"not a choice");
        }
        Stored::Transient { credential } => {
            seed_armed(&settings, 60, credential);
            secrets.fail_next_calls_transient(Owner::Preferences, 3);
        }
    }
}

fn seed_armed(settings: &Settings, grace: u32, credential: DeviceCredential) {
    settings.set_lock_mode(LockMode::Enabled).expect("on");
    settings.set_grace_seconds(grace).expect("grace");
    settings
        .set_device_credential(credential)
        .expect("credential");
}

fn start_values(state: AppState) -> StartValues {
    StartValues {
        lifecycle: Lifecycle {
            state,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::None,
        can_authenticate: CanAuthenticate::Nothing,
    }
}

fn navigation_over(settings: &Settings) -> (Navigation, Arc<Session>) {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let wiring = TestWiring::new(origin, Arc::new(Refusing), Arc::new(Stopped));
    let store = Arc::new(FakeSecretStore::new());
    let session =
        Arc::new(Session::with_refresh(store, &TestAuth::SignedOut, wiring).expect("session"));
    let inputs = StartInputs {
        server: None,
        landing: Landing::None,
        lock: settings.lock().get().state(),
    };
    let navigation = Navigation::start(&Handle::current(), session.auth_state(), &inputs);
    (navigation, session)
}

fn rig_with(stored: Stored, state: AppState, sign_out: Arc<ScriptedSignOut>) -> Rig {
    let dir = TempDir::new().expect("dir");
    let secrets = Arc::new(FakeSecretStore::new());
    seed(&secrets, &dir, stored);
    let file = dir.path().join("settings.json");
    let settings = Arc::new(gatuno_preferences::open(file, secrets.clone()));
    let prompt = Arc::new(FakeBiometricPrompt::new());
    let device = Arc::new(Device::with_port(prompt.clone(), start_values(state)));
    let (navigation, session) = navigation_over(&settings);
    let parts = Parts {
        settings: settings.clone(),
        device: device.clone(),
        sign_out: sign_out.clone(),
    };
    let machine = LockMachine::start(&Handle::current(), parts, navigation.clone());
    Rig {
        dir,
        secrets,
        prompt,
        device,
        settings,
        sign_out,
        machine,
        navigation,
        _session: session,
    }
}

fn rig(stored: Stored, state: AppState) -> Rig {
    rig_with(
        stored,
        state,
        ScriptedSignOut::answering(&[], Duration::ZERO),
    )
}

impl Rig {
    fn status(&self) -> LockStatus {
        self.machine.status().current()
    }

    /// Reports a lifecycle change and lets the machine read it: the watch keeps only the newest
    /// value, so two changes with no pause between could reach the machine as one.
    async fn lifecycle(&self, state: AppState, millis: u64) {
        self.device
            .set_lifecycle(state, ElapsedRealtime::from_millis(millis));
        sleep(Duration::from_millis(30)).await;
    }

    async fn unlock(&self) -> Result<(), UnlockError> {
        self.machine.commands().unlock().await
    }

    /// Answers the next prompt with `outcome` and asks for it.
    async fn unlock_with(&self, outcome: PromptOutcome) -> Result<(), UnlockError> {
        self.prompt.answer(outcome);
        self.unlock().await
    }

    async fn prompts(&self, count: usize) {
        eventually(|| self.prompt.calls().len() >= count).await;
    }
}

async fn poll_until(mut condition: impl FnMut() -> bool) {
    while !condition() {
        sleep(Duration::from_millis(5)).await;
    }
}

async fn eventually(condition: impl FnMut() -> bool) {
    let held = timeout(WAIT, poll_until(condition)).await;
    held.expect("the condition held");
}

async fn follow_until<T: Clone + PartialEq + Send + Sync>(watch: &mut Watch<T>, wanted: T) {
    while watch.current() != wanted {
        watch.changed().await.expect("the value is still watched");
    }
}

async fn reaches<T: Clone + PartialEq + Send + Sync>(watch: &mut Watch<T>, wanted: T) {
    let reached = timeout(WAIT, follow_until(watch, wanted)).await;
    reached.expect("the value was reached");
}

#[test]
fn the_state_starts_locked_with_the_lock_on_and_unlocked_with_it_off() {
    run(async {
        status_at_start(armed(60), LockStatus::Locked);
        status_at_start(Stored::Off, LockStatus::Unlocked);
        status_at_start(Stored::KeyGone, LockStatus::Locked);
    });
}

fn status_at_start(stored: Stored, wanted: LockStatus) {
    assert_eq!(rig(stored, AppState::Background).status(), wanted);
}

#[test]
fn a_late_subscriber_sees_the_current_status_and_the_cover_follows_it() {
    run(a_late_subscriber_sees_the_current_status_and_the_cover_follows_it_scenario());
}

async fn a_late_subscriber_sees_the_current_status_and_the_cover_follows_it_scenario() {
    let rig = rig(armed(60), AppState::Background);
    assert_eq!(rig.navigation.state().current().cover, Cover::Locked);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    assert_eq!(rig.machine.status().current(), LockStatus::Unlocked);
    eventually(|| rig.navigation.state().current().cover == Cover::Clear).await;
}

#[test]
fn a_start_with_an_activity_asks_for_the_prompt_once() {
    run(a_start_with_an_activity_asks_for_the_prompt_once_scenario());
}

async fn a_start_with_an_activity_asks_for_the_prompt_once_scenario() {
    let rig = rig(armed(60), AppState::Foreground);
    rig.prompt.answer(PromptOutcome::Cancelled);
    rig.prompts(1).await;
    sleep(SETTLE).await;
    rig.lifecycle(AppState::Foreground, 10).await;
    sleep(SETTLE).await;
    assert_eq!(rig.prompt.calls().len(), 1);
    assert_eq!(rig.status(), LockStatus::Locked);
}

#[test]
fn a_start_without_an_activity_asks_for_none_until_the_first_foreground() {
    run(a_start_without_an_activity_asks_for_none_until_the_first_foreground_scenario());
}

async fn a_start_without_an_activity_asks_for_none_until_the_first_foreground_scenario() {
    let rig = rig(armed(60), AppState::Background);
    sleep(SETTLE).await;
    assert!(rig.prompt.calls().is_empty());
    rig.prompt.answer(PromptOutcome::Success);
    rig.lifecycle(AppState::Foreground, 5_000).await;
    rig.prompts(1).await;
    reaches(&mut rig.machine.status(), LockStatus::Unlocked).await;
}

#[test]
fn each_grace_value_relocks_at_that_time_away_and_not_before() {
    run(each_grace_value_relocks_at_that_time_away_and_not_before_scenario());
}

async fn each_grace_value_relocks_at_that_time_away_and_not_before_scenario() {
    for grace in [30_u32, 60, 300, 900] {
        relocks_after(grace).await;
    }
    relocks_at_once().await;
}

/// Away for one millisecond less than the grace period keeps the app open; for the whole of it
/// the app locks and asks for the prompt.
async fn relocks_after(grace: u32) {
    let rig = rig(armed(grace), AppState::Background);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    let away = u64::from(grace).saturating_mul(1_000);
    rig.lifecycle(AppState::Foreground, 1_000).await;
    rig.lifecycle(AppState::Background, 2_000).await;
    rig.lifecycle(AppState::Foreground, away.saturating_add(1_999))
        .await;
    sleep(SETTLE).await;
    assert_eq!(rig.status(), LockStatus::Unlocked);
    locks_after_the_whole_period(&rig, away).await;
}

async fn locks_after_the_whole_period(rig: &Rig, away: u64) {
    rig.lifecycle(AppState::Background, 100_000).await;
    rig.prompt.answer(PromptOutcome::Cancelled);
    rig.lifecycle(AppState::Foreground, away.saturating_add(100_000))
        .await;
    rig.prompts(1).await;
    assert_eq!(rig.status(), LockStatus::Locked);
}

async fn relocks_at_once() {
    let rig = rig(armed(0), AppState::Background);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    rig.lifecycle(AppState::Foreground, 1_000).await;
    rig.lifecycle(AppState::Background, 2_000).await;
    rig.prompt.answer(PromptOutcome::Cancelled);
    rig.lifecycle(AppState::Foreground, 2_000).await;
    rig.prompts(1).await;
    assert_eq!(rig.status(), LockStatus::Locked);
}

#[test]
fn a_changed_grace_applies_at_the_next_foreground_without_a_restart() {
    run(a_changed_grace_applies_at_the_next_foreground_without_a_restart_scenario());
}

async fn a_changed_grace_applies_at_the_next_foreground_without_a_restart_scenario() {
    let rig = rig(armed(900), AppState::Background);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    rig.lifecycle(AppState::Foreground, 0).await;
    rig.lifecycle(AppState::Background, 1_000).await;
    rig.settings.set_grace_seconds(30).expect("grace");
    rig.prompt.answer(PromptOutcome::Cancelled);
    rig.lifecycle(AppState::Foreground, 40_000).await;
    rig.prompts(1).await;
    assert_eq!(rig.status(), LockStatus::Locked);
}

#[test]
fn a_lower_boot_time_at_resume_counts_as_away_long_enough() {
    run(a_lower_boot_time_at_resume_counts_as_away_long_enough_scenario());
}

async fn a_lower_boot_time_at_resume_counts_as_away_long_enough_scenario() {
    let rig = rig(armed(900), AppState::Background);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    rig.lifecycle(AppState::Foreground, 0).await;
    rig.lifecycle(AppState::Background, 500_000).await;
    rig.prompt.answer(PromptOutcome::Cancelled);
    rig.lifecycle(AppState::Foreground, 3_000).await;
    rig.prompts(1).await;
    assert_eq!(rig.status(), LockStatus::Locked);
}

#[test]
fn the_pause_the_prompt_causes_starts_no_time_away_and_opens_no_second_prompt() {
    run(the_pause_the_prompt_causes_starts_no_time_away_and_opens_no_second_prompt_scenario());
}

async fn the_pause_the_prompt_causes_starts_no_time_away_and_opens_no_second_prompt_scenario() {
    let rig = rig(armed(0), AppState::Foreground);
    let pending = rig.prompt.pending();
    rig.prompts(1).await;
    let showing = rig.device.prompt_showing().current();
    assert_eq!(showing, gatuno_device::PromptShowing::Showing);
    rig.lifecycle(AppState::Background, 1_000).await;
    rig.lifecycle(AppState::Foreground, 1_200).await;
    pending.release(PromptOutcome::Success);
    reaches(&mut rig.machine.status(), LockStatus::Unlocked).await;
    sleep(SETTLE).await;
    assert_eq!(
        (rig.prompt.calls().len(), rig.status()),
        (1, LockStatus::Unlocked)
    );
}

#[test]
fn concurrent_unlock_requests_share_one_prompt() {
    run(concurrent_unlock_requests_share_one_prompt_scenario());
}

async fn concurrent_unlock_requests_share_one_prompt_scenario() {
    let rig = rig(armed(60), AppState::Background);
    let pending = rig.prompt.pending();
    let both = tokio::join!(
        rig.unlock(),
        second_request(&rig),
        release_when_joined(&rig, pending)
    );
    assert_eq!((both.0, both.1), (Ok(()), Ok(())));
    assert_eq!(rig.prompt.calls().len(), 1);
}

/// Asks once the first request has opened the prompt, so it joins it.
async fn second_request(rig: &Rig) -> Result<(), UnlockError> {
    eventually(|| rig.prompt.calls().len() == 1).await;
    rig.unlock().await
}

async fn release_when_joined(rig: &Rig, pending: PendingPrompt) {
    let mut joiners = rig.device.prompt_joiners();
    let joined = timeout(WAIT, follow_until_joined(&mut joiners)).await;
    joined.expect("a request joined");
    pending.release(PromptOutcome::Success);
}

async fn follow_until_joined(joiners: &mut gatuno_device::Watch<usize>) {
    while joiners.current() < 1 {
        joiners.changed().await.expect("joiners");
    }
}

#[test]
fn a_value_unreadable_for_now_keeps_the_state_locked_and_is_read_again_on_the_next_request() {
    run(a_value_unreadable_for_now_keeps_the_state_locked_and_is_read_again_on_the_next_request_scenario());
}

async fn a_value_unreadable_for_now_keeps_the_state_locked_and_is_read_again_on_the_next_request_scenario()
 {
    let rig = rig(
        Stored::Transient {
            credential: DeviceCredential::Denied,
        },
        AppState::Background,
    );
    assert_eq!(rig.status(), LockStatus::Locked);
    assert_eq!(
        rig.settings.lock().get().state(),
        LockState::StillLocked(Unreadable::ForNow)
    );
    rig.unlock_with(PromptOutcome::Cancelled)
        .await
        .expect_err("cancelled");
    assert_eq!(rig.status(), LockStatus::Locked);
    // The read of the second request sees the stored value: no fallback.
    rig.unlock_with(PromptOutcome::Cancelled)
        .await
        .expect_err("cancelled");
    assert_eq!(rig.prompt.calls().last(), Some(&CredentialFallback::Denied));
}

#[test]
fn a_lost_key_with_a_passed_prompt_writes_lock_on_sixty_seconds_and_fallback_allowed() {
    run(
        a_lost_key_with_a_passed_prompt_writes_lock_on_sixty_seconds_and_fallback_allowed_scenario(
        ),
    );
}

async fn a_lost_key_with_a_passed_prompt_writes_lock_on_sixty_seconds_and_fallback_allowed_scenario()
 {
    let rig = rig(Stored::KeyGone, AppState::Background);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    let lock = rig.settings.lock().get();
    assert_eq!(lock.mode, ProtectedRead::Value(LockMode::Enabled));
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(60));
    assert_eq!(
        lock.credential,
        ProtectedRead::Value(DeviceCredential::Allowed)
    );
    assert_eq!(rig.settings.lock_choices().get(), LockChoices::Replaced);
}

#[test]
fn a_value_still_readable_after_the_loss_keeps_what_the_person_had() {
    run(a_value_still_readable_after_the_loss_keeps_what_the_person_had_scenario());
}

async fn a_value_still_readable_after_the_loss_keeps_what_the_person_had_scenario() {
    let rig = rig(Stored::OneReadable, AppState::Background);
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    let lock = rig.settings.lock().get();
    assert_eq!(lock.mode, ProtectedRead::Value(LockMode::Enabled));
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(120));
}

#[test]
fn a_failed_prompt_after_a_loss_writes_nothing() {
    run(a_failed_prompt_after_a_loss_writes_nothing_scenario());
}

async fn a_failed_prompt_after_a_loss_writes_nothing_scenario() {
    let rig = rig(Stored::KeyGone, AppState::Background);
    rig.unlock_with(PromptOutcome::Failed)
        .await
        .expect_err("failed");
    assert_eq!(rig.status(), LockStatus::Locked);
    assert_eq!(
        rig.settings.refresh_lock().state(),
        LockState::StillLocked(Unreadable::KeyGone)
    );
}

#[test]
fn every_outcome_of_the_gate_has_its_state_with_readable_and_unreadable_values() {
    run(every_outcome_of_the_gate_has_its_state_with_readable_and_unreadable_values_scenario());
}

async fn every_outcome_of_the_gate_has_its_state_with_readable_and_unreadable_values_scenario() {
    let table = [
        (PromptOutcome::Success, LockStatus::Unlocked),
        (PromptOutcome::Cancelled, LockStatus::Locked),
        (PromptOutcome::Failed, LockStatus::Locked),
        (PromptOutcome::LockedOut, LockStatus::Locked),
        (PromptOutcome::NoUi, LockStatus::Locked),
        (PromptOutcome::NoScreenLock, LockStatus::LockedCannotPrompt),
        (
            PromptOutcome::NoBiometricsEnrolled,
            LockStatus::LockedCannotPrompt,
        ),
        (PromptOutcome::NoSensor, LockStatus::LockedCannotPrompt),
        (PromptOutcome::Unavailable, LockStatus::LockedCannotPrompt),
    ];
    for (outcome, wanted) in table {
        check_outcome(armed(60), outcome, wanted).await;
        check_outcome(Stored::KeyGone, outcome, wanted).await;
    }
}

async fn check_outcome(stored: Stored, outcome: PromptOutcome, wanted: LockStatus) {
    let rig = rig(stored, AppState::Background);
    let answer = rig.unlock_with(outcome).await;
    assert_eq!(rig.status(), wanted, "{outcome:?}");
    assert_eq!(
        answer.is_ok(),
        outcome == PromptOutcome::Success,
        "{outcome:?}"
    );
}

#[test]
fn no_biometrics_enrolled_cannot_prompt_with_the_fallback_on_and_off() {
    run(no_biometrics_enrolled_cannot_prompt_with_the_fallback_on_and_off_scenario());
}

async fn no_biometrics_enrolled_cannot_prompt_with_the_fallback_on_and_off_scenario() {
    for credential in [DeviceCredential::Allowed, DeviceCredential::Denied] {
        let rig = rig(
            Stored::Armed {
                grace: 60,
                credential,
            },
            AppState::Background,
        );
        let answer = rig.unlock_with(PromptOutcome::NoBiometricsEnrolled).await;
        assert_eq!(answer, Err(UnlockError::NoBiometricsEnrolled));
        assert_eq!(rig.status(), LockStatus::LockedCannotPrompt);
    }
}

#[test]
fn cannot_prompt_is_left_only_by_a_later_request_or_the_reset() {
    run(cannot_prompt_is_left_only_by_a_later_request_or_the_reset_scenario());
}

async fn cannot_prompt_is_left_only_by_a_later_request_or_the_reset_scenario() {
    let rig = rig(armed(60), AppState::Background);
    rig.unlock_with(PromptOutcome::NoSensor)
        .await
        .expect_err("no sensor");
    rig.unlock_with(PromptOutcome::Cancelled)
        .await
        .expect_err("cancelled");
    assert_eq!(rig.status(), LockStatus::Locked);
    rig.unlock_with(PromptOutcome::Unavailable)
        .await
        .expect_err("unavailable");
    rig.unlock_with(PromptOutcome::Success)
        .await
        .expect("unlocked");
    assert_eq!(rig.status(), LockStatus::Unlocked);
}

impl Rig {
    async fn reset(&self) -> Result<(), ResetError> {
        self.machine.commands().reset().await
    }

    /// Gets the app into "locked, cannot prompt".
    async fn cannot_prompt(&self) {
        let answer = self.unlock_with(PromptOutcome::NoSensor).await;
        assert_eq!(answer, Err(UnlockError::NoSensor));
    }

    /// The three values as the store reads them now.
    fn values(&self) -> (LockMode, u32, DeviceCredential) {
        let lock = self.settings.lock().get();
        (
            lock.mode.readable().expect("mode"),
            lock.grace_seconds.readable().expect("grace"),
            lock.credential.readable().expect("credential"),
        )
    }
}

const OFF_AND_DEFAULTS: (LockMode, u32, DeviceCredential) =
    (LockMode::Disabled, 60, DeviceCredential::Allowed);

#[test]
fn the_reset_writes_the_lock_off_and_unlocks_with_readable_and_unreadable_values() {
    run(async {
        reset_from(armed(300)).await;
        reset_from(Stored::KeyGone).await;
    });
}

async fn reset_from(stored: Stored) {
    let rig = rig(stored, AppState::Background);
    rig.cannot_prompt().await;
    assert_eq!(rig.reset().await, Ok(()));
    assert_eq!(
        (rig.status(), rig.values()),
        (LockStatus::Unlocked, OFF_AND_DEFAULTS)
    );
    assert_eq!(rig.sign_out.runs(), 1);
    reaches(&mut rig.machine.enabled(), LockEnabled::Disabled).await;
    // The grace period the person had, or may have had, is gone.
    assert_eq!(rig.settings.lock_choices().get(), LockChoices::Replaced);
}

#[test]
fn the_reset_outside_the_cannot_prompt_state_fails_and_signs_nobody_out() {
    run(async {
        reset_fails_from(armed(60), None).await;
        reset_fails_from(armed(60), Some(PromptOutcome::Cancelled)).await;
        reset_fails_from(Stored::Off, None).await;
    });
}

async fn reset_fails_from(stored: Stored, outcome: Option<PromptOutcome>) {
    let rig = rig(stored, AppState::Background);
    if let Some(outcome) = outcome {
        rig.unlock_with(outcome).await.expect_err("did not unlock");
    }
    assert_eq!(rig.reset().await, Err(ResetError::NotCannotPrompt));
    assert_eq!(rig.sign_out.runs(), 0);
}

#[test]
fn a_pending_sign_out_result_still_turns_the_lock_off() {
    run(async {
        let sign_out = ScriptedSignOut::answering(&[SignOutResult::MarkedPending], Duration::ZERO);
        let rig = rig_with(armed(60), AppState::Background, sign_out);
        rig.cannot_prompt().await;
        assert_eq!(rig.reset().await, Ok(()));
        assert_eq!(
            (rig.status(), rig.values()),
            (LockStatus::Unlocked, OFF_AND_DEFAULTS)
        );
    });
}

#[test]
fn a_sign_out_that_may_leave_tokens_writes_nothing_and_a_new_reset_runs_it_again() {
    run(async {
        let results = [SignOutResult::MayRemain, SignOutResult::Cleared];
        let sign_out = ScriptedSignOut::answering(&results, Duration::ZERO);
        let rig = rig_with(armed(300), AppState::Background, sign_out);
        rig.cannot_prompt().await;
        assert_eq!(rig.reset().await, Err(ResetError::SessionMayRemain));
        let kept = (LockStatus::LockedCannotPrompt, LockMode::Enabled, 300);
        assert_eq!((rig.status(), rig.values().0, rig.values().1), kept);
        assert_eq!(cold_start_state(&rig), LockState::Enabled);
        assert_eq!(rig.reset().await, Ok(()));
        assert_eq!(
            (rig.sign_out.runs(), rig.status()),
            (2, LockStatus::Unlocked)
        );
    });
}

/// What a start over the same store reads.
fn cold_start_state(rig: &Rig) -> LockState {
    let file = rig.dir.path().join("settings.json");
    gatuno_preferences::open(file, rig.secrets.clone())
        .refresh_lock()
        .state()
}

#[test]
fn a_failed_write_of_the_lock_values_keeps_the_state() {
    run(async {
        let rig = rig(armed(60), AppState::Background);
        rig.cannot_prompt().await;
        // Over the old values, and then under a new key.
        rig.secrets.fail_next_writes(Owner::Preferences, 2);
        assert_eq!(rig.reset().await, Err(ResetError::ValuesNotWritten));
        stays_on(&rig);
        assert_eq!(rig.status(), LockStatus::LockedCannotPrompt);
        assert_eq!(rig.reset().await, Ok(()));
        assert_eq!(cold_start_state(&rig), LockState::Disabled);
    });
}

/// The lock counts as on, for the window now and for a start after this process.
fn stays_on(rig: &Rig) {
    assert_eq!(rig.machine.enabled().current(), LockEnabled::Enabled);
    assert_ne!(cold_start_state(rig), LockState::Disabled);
}

#[test]
fn values_that_could_not_be_written_again_keep_the_lock_on_until_a_prompt_writes_them() {
    run(async {
        let rig = rig(Stored::KeyGone, AppState::Background);
        rig.secrets.fail_next_writes(Owner::Preferences, 1);
        // The first write finds the lost key; the one under the new key is the one that fails.
        let failed = rig.unlock_with(PromptOutcome::Success).await;
        assert_eq!(failed, Err(UnlockError::ValuesNotRewritten));
        assert_eq!(rig.status(), LockStatus::Locked);
        sleep(SETTLE).await;
        stays_on(&rig);
        assert_eq!(rig.unlock_with(PromptOutcome::Success).await, Ok(()));
        assert_eq!(cold_start_state(&rig), LockState::Enabled);
    });
}

/// The key fails at every use, in a way the store takes for a failure that passes.
#[test]
fn a_key_that_never_works_again_does_not_hold_up_the_reset() {
    run(async {
        let rig = rig(armed(60), AppState::Background);
        rig.secrets.jam(Owner::Preferences);
        rig.cannot_prompt().await;
        assert_eq!(rig.reset().await, Ok(()));
        assert_eq!(rig.status(), LockStatus::Unlocked);
        assert_eq!(cold_start_state(&rig), LockState::Disabled);
    });
}

#[test]
fn a_key_that_never_works_again_does_not_hold_up_an_unlock_after_a_rewrite_that_stopped() {
    run(async {
        // What a process that ended in the middle of a rewrite left.
        let rig = rig(armed(60), AppState::Background);
        rig.secrets.jam(Owner::Preferences);
        let mark = rig.dir.path().join("settings.json.lock-rewrite");
        std::fs::write(mark, "").expect("mark");
        assert_eq!(rig.unlock_with(PromptOutcome::Success).await, Ok(()));
        assert_eq!(rig.status(), LockStatus::Unlocked);
        assert_eq!(cold_start_state(&rig), LockState::Enabled);
    });
}

/// Whether `state` shows an app without its cover as of the return at `millis`.
fn open_as_of(state: &NavigationState, millis: u64) -> bool {
    let elapsed = ElapsedRealtime::from_millis(millis);
    let as_of_return = matches!(
        state.cover_basis,
        CoverBasis::AsOf { lifecycle } if lifecycle.elapsed == elapsed
    );
    as_of_return && state.cover == Cover::Clear
}

/// Reads every state there is, without waiting for a change: a watch gives only the last of several.
fn watch_for_open(state: &Watch<NavigationState>, millis: u64, stop: &AtomicBool) -> bool {
    let mut seen = false;
    while !stop.load(Ordering::SeqCst) {
        seen |= open_as_of(&state.current(), millis);
    }
    seen
}

/// A return that locks, read by another thread all the time it is handled.
async fn a_return_that_locks_shows_open() -> bool {
    let rig = rig(armed(30), AppState::Background);
    let unlocked = rig.unlock_with(PromptOutcome::Success).await;
    unlocked.expect("unlocked");
    rig.lifecycle(AppState::Background, 1_000).await;
    let (state, stop) = (rig.navigation.state(), Arc::new(AtomicBool::new(false)));
    let (ready, begun) = std::sync::mpsc::channel();
    let ended = Arc::clone(&stop);
    let reader = std::thread::spawn(move || {
        ready.send(()).expect("told");
        watch_for_open(&state, 60_000, &ended)
    });
    begun.recv().expect("reading");
    rig.device
        .set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(60_000));
    assert_eq!(cover_as_of(&rig, 60_000).await, Cover::Locked);
    stop.store(true, Ordering::SeqCst);
    reader.join().expect("read")
}

async fn rounds_that_showed_open(rounds: usize) -> usize {
    let mut seen = 0_usize;
    for _round in 0..rounds {
        seen = seen.saturating_add(usize::from(a_return_that_locks_shows_open().await));
    }
    seen
}

/// Many rounds: a state that is there for a moment only is not read each time.
#[test]
fn no_state_says_that_a_return_that_locks_was_handled_with_the_app_open() {
    run(async {
        assert_eq!(rounds_that_showed_open(200).await, 0);
    });
}

/// Reads the state until the cover takes the foreground at `millis` into account, and answers the
/// cover published with it.
async fn cover_as_of(rig: &Rig, millis: u64) -> Cover {
    let mut state = rig.navigation.state();
    let wanted = CoverBasis::AsOf {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(millis),
        },
    };
    while state.current().cover_basis != wanted {
        state.changed().await.expect("the state is still watched");
    }
    state.current().cover
}

/// Away from `left` to `back`: the cover published with that return.
async fn cover_after(rig: &Rig, left: u64, back: u64) -> Cover {
    rig.lifecycle(AppState::Background, left).await;
    rig.device
        .set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(back));
    cover_as_of(rig, back).await
}

#[test]
fn a_return_is_told_as_handled_only_with_the_cover_it_brought() {
    run(async {
        let rig = rig(armed(30), AppState::Background);
        let unlocked = rig.unlock_with(PromptOutcome::Success).await;
        unlocked.expect("unlocked");
        assert_eq!(cover_after(&rig, 1_000, 20_000).await, Cover::Clear);
        assert_eq!(cover_after(&rig, 30_000, 60_000).await, Cover::Locked);
    });
}

#[test]
fn a_lock_that_is_off_waits_for_no_lifecycle_change_and_one_turned_on_does() {
    run(async {
        let rig = rig(Stored::Off, AppState::Foreground);
        let mut state = rig.navigation.state();
        assert_eq!(state.current().cover_basis, CoverBasis::LockOff);
        rig.lifecycle(AppState::Background, 1_000).await;
        rig.lifecycle(AppState::Foreground, 2_000).await;
        assert!(timeout(SETTLE, state.changed()).await.is_err(), "told");
        rig.settings.set_lock_mode(LockMode::Enabled).expect("on");
        assert_eq!(cover_as_of(&rig, 2_000).await, Cover::Clear);
        rig.settings.set_lock_mode(LockMode::Disabled).expect("off");
        sleep(SETTLE).await;
        assert_eq!(state.current().cover_basis, CoverBasis::LockOff);
    });
}

#[test]
fn a_reset_after_which_a_prompt_can_run_again_says_that_the_lock_is_still_on() {
    run(async {
        let delay = Duration::from_millis(100);
        let sign_out = ScriptedSignOut::answering(&[SignOutResult::Cleared], delay);
        let rig = rig_with(armed(60), AppState::Background, sign_out);
        rig.cannot_prompt().await;
        let cancelled = rig.unlock_with(PromptOutcome::Cancelled);
        let (reset, unlock) = tokio::join!(rig.reset(), cancelled);
        assert_eq!(unlock, Err(UnlockError::Cancelled));
        assert_eq!(reset, Err(ResetError::ValuesNotWritten));
        assert_eq!((rig.status(), rig.sign_out.runs()), (LockStatus::Locked, 1));
        assert_eq!(cold_start_state(&rig), LockState::Enabled);
    });
}

#[test]
fn two_resets_at_once_run_one_sequence_and_the_second_fails_as_outside_the_state() {
    run(async {
        let sign_out =
            ScriptedSignOut::answering(&[SignOutResult::Cleared], Duration::from_millis(100));
        let rig = rig_with(armed(60), AppState::Background, sign_out);
        rig.cannot_prompt().await;
        let (first, second) = (rig.reset(), rig.reset());
        let mut answers = <[_; 2]>::from(tokio::join!(first, second));
        answers.sort_by_key(Result::is_err);
        assert_eq!(answers, [Ok(()), Err(ResetError::NotCannotPrompt)]);
        assert_eq!(rig.sign_out.runs(), 1);
    });
}

#[test]
fn the_lock_switch_is_on_when_unreadable_and_follows_the_setting() {
    run(async {
        let unreadable = rig(Stored::KeyGone, AppState::Background);
        assert_eq!(unreadable.machine.enabled().current(), LockEnabled::Enabled);
        let rig = rig(Stored::Off, AppState::Background);
        let mut enabled = rig.machine.enabled();
        assert_eq!(enabled.current(), LockEnabled::Disabled);
        rig.settings.set_lock_mode(LockMode::Enabled).expect("on");
        reaches(&mut enabled, LockEnabled::Enabled).await;
        rig.settings.set_lock_mode(LockMode::Disabled).expect("off");
        reaches(&mut enabled, LockEnabled::Disabled).await;
    });
}

/// What the machine says it takes is what it then asks the prompt for.
async fn takes(stored: Stored, wanted: UnlockAccepts, asked: CredentialFallback) {
    let rig = rig(stored, AppState::Background);
    assert_eq!(rig.machine.accepts(), wanted);
    let outcome = rig.unlock_with(PromptOutcome::Cancelled).await;
    assert_eq!(outcome, Err(UnlockError::Cancelled));
    assert_eq!(rig.prompt.calls(), [asked]);
}

#[test]
fn what_an_unlock_takes_follows_the_stored_credential_choice() {
    run(async {
        let denied = Stored::Armed {
            grace: 60,
            credential: DeviceCredential::Denied,
        };
        let allowed = CredentialFallback::Allowed;
        takes(armed(60), UnlockAccepts::DeviceCredential, allowed).await;
        takes(Stored::KeyGone, UnlockAccepts::DeviceCredential, allowed).await;
        takes(
            denied,
            UnlockAccepts::BiometricOnly,
            CredentialFallback::Denied,
        )
        .await;
    });
}

/// Two changes with nothing between them reach the machine as one value: the runtime of these
/// tests has one thread and the clock is paused, so no task runs between the two calls.
fn merged_background_and_foreground(rig: &Rig, back_at: u64) {
    rig.device
        .set_lifecycle(AppState::Background, ElapsedRealtime::from_millis(2_000));
    rig.device
        .set_lifecycle(AppState::Foreground, ElapsedRealtime::from_millis(back_at));
}

#[test]
fn a_background_merged_into_a_foreground_still_relocks_after_the_grace_period() {
    run(async {
        let rig = rig(armed(30), AppState::Background);
        rig.unlock_with(PromptOutcome::Success)
            .await
            .expect("unlocked");
        rig.lifecycle(AppState::Foreground, 1_000).await;
        rig.prompt.answer(PromptOutcome::Cancelled);
        merged_background_and_foreground(&rig, 100_000);
        rig.prompts(2).await;
        assert_eq!(rig.status(), LockStatus::Locked);
    });
}

#[test]
fn a_background_merged_into_a_foreground_within_the_grace_period_keeps_the_app_open() {
    run(async {
        let rig = rig(armed(30), AppState::Background);
        rig.unlock_with(PromptOutcome::Success)
            .await
            .expect("unlocked");
        rig.lifecycle(AppState::Foreground, 1_000).await;
        merged_background_and_foreground(&rig, 1_500);
        sleep(SETTLE).await;
        assert_eq!(
            (rig.status(), rig.prompt.calls().len()),
            (LockStatus::Unlocked, 1)
        );
    });
}

#[test]
fn leaving_during_the_prompt_of_the_settings_page_counts_as_time_away() {
    run(async {
        let rig = rig(armed(0), AppState::Background);
        rig.unlock_with(PromptOutcome::Success)
            .await
            .expect("unlocked");
        rig.lifecycle(AppState::Foreground, 1_000).await;
        let page = rig.settings_page_prompt().await;
        rig.lifecycle(AppState::Background, 2_000).await;
        rig.prompt.answer(PromptOutcome::Cancelled);
        page.finish().await;
        rig.lifecycle(AppState::Foreground, 3_000).await;
        rig.prompts(3).await;
        assert_eq!(rig.status(), LockStatus::Locked);
    });
}

/// A prompt the settings page opens through the same gate while the app is unlocked.
struct PagePrompt {
    pending: PendingPrompt,
    task: tokio::task::JoinHandle<PromptOutcome>,
}

impl PagePrompt {
    async fn finish(self) {
        self.pending.release(PromptOutcome::Success);
        assert_eq!(self.task.await.expect("task"), PromptOutcome::Success);
    }
}

impl Rig {
    async fn settings_page_prompt(&self) -> PagePrompt {
        let before = self.prompt.calls().len();
        let pending = self.prompt.pending();
        let device = self.device.clone();
        let task = tokio::spawn(page_prompt(device));
        self.prompts(before.saturating_add(1)).await;
        PagePrompt { pending, task }
    }
}

#[test]
fn an_unreadable_credential_value_asks_for_a_biometric_only_while_it_cannot_be_read() {
    run(async {
        let rig = rig(armed(60), AppState::Background);
        rig.secrets.fail_next_calls_transient(Owner::Preferences, 3);
        rig.unlock_with(PromptOutcome::Cancelled)
            .await
            .expect_err("cancelled");
        rig.unlock_with(PromptOutcome::Cancelled)
            .await
            .expect_err("cancelled");
        let calls = rig.prompt.calls();
        assert_eq!(
            calls,
            [CredentialFallback::Denied, CredentialFallback::Allowed]
        );
    });
}

#[test]
fn a_biometric_only_unlock_while_a_prompt_accepts_the_screen_lock_is_busy_and_changes_nothing() {
    run(async {
        let rig = rig(armed(60), AppState::Background);
        rig.cannot_prompt().await;
        let page = rig.settings_page_prompt().await;
        let asked = rig.prompt.calls().len();
        // Unreadable for now, so the request is for a biometric only.
        rig.secrets.fail_next_calls_transient(Owner::Preferences, 3);
        assert_eq!(rig.unlock().await, Err(UnlockError::Busy));
        page.finish().await;
        assert_eq!(rig.status(), LockStatus::LockedCannotPrompt);
        assert_eq!(rig.prompt.calls().len(), asked);
    });
}

#[test]
fn an_unlock_that_passes_during_the_sign_out_of_a_reset_is_not_written_off() {
    run(async {
        let sign_out =
            ScriptedSignOut::answering(&[SignOutResult::Cleared], Duration::from_millis(100));
        let rig = rig_with(armed(300), AppState::Background, sign_out);
        rig.cannot_prompt().await;
        let pending = rig.prompt.pending();
        let (first, second) = (rig.reset(), rig.unlock());
        let release = release_after(&rig, pending, (10, PromptOutcome::Success));
        let (reset, unlock, ()) = tokio::join!(first, second, release);
        assert_eq!((reset, unlock), (Err(ResetError::NotCannotPrompt), Ok(())));
        assert_eq!(
            (rig.status(), rig.values().0),
            (LockStatus::Unlocked, LockMode::Enabled)
        );
    });
}

#[test]
fn a_prompt_that_fails_after_the_reset_unlocked_the_app_does_not_cover_it_again() {
    run(async {
        let sign_out =
            ScriptedSignOut::answering(&[SignOutResult::Cleared], Duration::from_millis(10));
        let rig = rig_with(armed(300), AppState::Background, sign_out);
        rig.cannot_prompt().await;
        let pending = rig.prompt.pending();
        let (first, second) = (rig.unlock(), rig.reset());
        let release = release_after(&rig, pending, (50, PromptOutcome::Failed));
        let (unlock, reset, ()) = tokio::join!(first, second, release);
        assert_eq!((unlock, reset), (Err(UnlockError::Failed), Ok(())));
        assert_eq!(
            (rig.status(), rig.values().0),
            (LockStatus::Unlocked, LockMode::Disabled)
        );
    });
}

async fn page_prompt(device: Arc<Device>) -> PromptOutcome {
    device.request_prompt(CredentialFallback::Allowed).await
}

/// Waits until the second prompt of the test is open, then ends it after `millis`.
async fn release_after(rig: &Rig, pending: PendingPrompt, (millis, outcome): (u64, PromptOutcome)) {
    rig.prompts(2).await;
    sleep(Duration::from_millis(millis)).await;
    pending.release(outcome);
}
