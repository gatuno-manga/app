//! The lock state machine (#429). Named `lock_state`, not `lock`, so its ffi file does not clash
//! with `app_lock.rs` of the `app-lock` crate.
//!
//! The app starts locked when the lock is on, re-locks after the grace period and asks for the
//! prompt through the one prompt gate of `gatuno-device`. It holds no prompt and no "prompt open"
//! value of its own: whether one shows is the gate's value. Time away is measured on the boot
//! clock the shell supplies with each lifecycle change; this module reads no wall-clock time.
//!
//! The lock values are read from `gatuno-preferences`. No PIN or credential exists here: the
//! prompt belongs to the OS, and only the three lock values (switch, grace, device credential)
//! are read and, by recover, written. Nothing of them is logged.
//!
//! [`LockStatus::LockedCannotPrompt`] is the third state: the gate answered that the prompt
//! cannot run. Only a later unlock request with another outcome, or [`LockMachine::reset`],
//! leaves it. Reset signs out through the one sign-out sequence of the app and then writes the
//! lock as off; it is the only path that writes "off" without a passed authentication.
//!
//! The cover of `navigation` follows the status: locked and "cannot prompt" both show it. It is
//! published with the lifecycle change it takes into account, so the shell can wait for that.

use std::fmt::Debug;
use std::ops::Not;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use gatuno_device::{
    AppState, CredentialFallback, Device, ElapsedRealtime, Lifecycle, PromptOutcome, PromptShowing,
    Watch as DeviceWatch,
};
use gatuno_preferences::{
    DeviceCredential, LockMode, LockSnapshot, LockState, LockValues, ProtectedRead, Settings,
};
use tokio::runtime::Handle;
use tokio::sync::{Mutex, watch};
use tokio::task::JoinHandle;

use crate::navigation::{Cover, CoverBasis, Navigation, Watch};
use crate::sign_out::{Boxed, SignOut, SignOutResult};

/// The grace period of a lock whose values were lost, and of a value that cannot be read.
pub const DEFAULT_GRACE_SECONDS: u32 = 60;

/// Whether the app is locked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockStatus {
    /// The app is open.
    Unlocked,
    /// The app is covered until an unlock request succeeds.
    Locked,
    /// The app is covered and the device cannot show the prompt: the cover offers Reset.
    LockedCannotPrompt,
}

/// The lock switch as the cover reads it for `FLAG_SECURE`. A value that cannot be read counts
/// as on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockEnabled {
    /// The lock is on, or its switch cannot be read.
    Enabled,
    /// The lock is off.
    Disabled,
}

/// What an unlock request takes as a proof, for the wording of the cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnlockAccepts {
    /// A biometric or the screen lock of the device.
    DeviceCredential,
    /// A biometric alone.
    BiometricOnly,
}

/// Why an unlock request did not unlock: one case per outcome of the gate that is not success,
/// and the write that recover could not make. The state is as the table of #429 says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum UnlockError {
    /// The person dismissed the prompt.
    #[error("cancelled")]
    Cancelled,
    /// Too many failed attempts.
    #[error("locked out")]
    LockedOut,
    /// The device has no screen lock.
    #[error("no screen lock")]
    NoScreenLock,
    /// No biometric is enrolled.
    #[error("no biometrics enrolled")]
    NoBiometricsEnrolled,
    /// The device has no sensor.
    #[error("no sensor")]
    NoSensor,
    /// The authenticators cannot be used now.
    #[error("unavailable")]
    Unavailable,
    /// The authentication failed.
    #[error("failed")]
    Failed,
    /// No Activity is resumed.
    #[error("no UI")]
    NoUi,
    /// A prompt that accepts the screen lock is showing and this request needs a biometric; it
    /// asked nothing and changed nothing.
    #[error("another prompt is showing")]
    Busy,
    /// The prompt passed and the lost values could not be written again: the app stays locked.
    #[error("the lock values could not be rewritten")]
    ValuesNotRewritten,
}

/// Why a reset failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ResetError {
    /// The app is not in the "locked, cannot prompt" state.
    #[error("not locked with a prompt that cannot run")]
    NotCannotPrompt,
    /// The sign-out may have left tokens behind; nothing was written and the app stays locked.
    #[error("the sign-out may not have cleared the session")]
    SessionMayRemain,
    /// The person is signed out and the lock was not turned off: the values could not be written,
    /// or a prompt could run again by then.
    #[error("the lock values could not be written")]
    ValuesNotWritten,
}

/// The sign-out sequence the reset runs.
pub trait SignOutRun: Debug + Send + Sync {
    /// Runs the sequence from any auth state and returns what it left in the secret store.
    fn run(&self) -> Boxed<'_, SignOutResult>;
}

impl SignOutRun for SignOut {
    fn run(&self) -> Boxed<'_, SignOutResult> {
        Box::pin(Self::run(self))
    }
}

/// What the machine is built over.
#[derive(Debug, Clone)]
pub struct Parts {
    /// The lock values.
    pub settings: Arc<Settings>,
    /// The prompt gate and the lifecycle value.
    pub device: Arc<Device>,
    /// The sign-out sequence of the reset.
    pub sign_out: Arc<dyn SignOutRun>,
}

#[derive(Debug)]
struct Inner {
    parts: Parts,
    status: watch::Sender<LockStatus>,
    enabled: watch::Sender<LockEnabled>,
    /// Serialises what follows a prompt: the write of recover and the new status.
    finishing: Mutex<()>,
    /// Serialises resets: a second one waits and then sees the state the first left.
    resetting: Mutex<()>,
    /// Prompts this machine decided to ask for and has not finished: the pause such a prompt
    /// causes is its own even before the gate says "showing".
    asking: AtomicUsize,
    /// Where the cover is published.
    navigation: Navigation,
    /// The last lifecycle change handled. Held while the cover is published, so the newest status
    /// is always the last one published.
    handled: std::sync::Mutex<Option<Lifecycle>>,
}

/// The lock state machine and the tasks that drive it. Dropping it stops them.
#[derive(Debug)]
pub struct LockMachine {
    inner: Arc<Inner>,
    tasks: Vec<JoinHandle<()>>,
}

impl Drop for LockMachine {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
    }
}

const fn status_at_start(lock: LockState) -> LockStatus {
    match lock {
        LockState::Disabled => LockStatus::Unlocked,
        LockState::Enabled | LockState::StillLocked(_) => LockStatus::Locked,
    }
}

const fn enabled_of(lock: LockState) -> LockEnabled {
    match lock {
        LockState::Disabled => LockEnabled::Disabled,
        LockState::Enabled | LockState::StillLocked(_) => LockEnabled::Enabled,
    }
}

/// A value unreadable for now gives the stricter answer (biometric only): a store that fails for a
/// moment must not widen what unlocks the app. A key that is gone gives the default, allowed,
/// because the person could otherwise be shut out on a device with no biometric; recover then
/// writes the default under a fresh key.
const fn fallback_of(snapshot: &LockSnapshot) -> CredentialFallback {
    match snapshot.credential {
        ProtectedRead::Value(DeviceCredential::Denied)
        | ProtectedRead::Missing(DeviceCredential::Denied)
        | ProtectedRead::UnreadableForNow => CredentialFallback::Denied,
        ProtectedRead::Value(DeviceCredential::Allowed)
        | ProtectedRead::Missing(DeviceCredential::Allowed)
        | ProtectedRead::KeyGone => CredentialFallback::Allowed,
    }
}

/// The error of an outcome that does not unlock; `None` for success.
const fn error_of(outcome: PromptOutcome) -> Option<UnlockError> {
    match outcome {
        PromptOutcome::Success => None,
        PromptOutcome::Cancelled => Some(UnlockError::Cancelled),
        PromptOutcome::LockedOut => Some(UnlockError::LockedOut),
        PromptOutcome::NoScreenLock => Some(UnlockError::NoScreenLock),
        PromptOutcome::NoBiometricsEnrolled => Some(UnlockError::NoBiometricsEnrolled),
        PromptOutcome::NoSensor => Some(UnlockError::NoSensor),
        PromptOutcome::Unavailable => Some(UnlockError::Unavailable),
        PromptOutcome::Failed => Some(UnlockError::Failed),
        PromptOutcome::NoUi => Some(UnlockError::NoUi),
        PromptOutcome::Busy => Some(UnlockError::Busy),
    }
}

/// The status a request that did not unlock leaves: the four "cannot run" outcomes give the
/// distinct one, whatever the stored values. `None` keeps the status: a busy gate asked nothing,
/// and the request behind the open prompt sets the status when that one ends.
const fn status_after(outcome: PromptOutcome) -> Option<LockStatus> {
    match outcome {
        PromptOutcome::NoScreenLock
        | PromptOutcome::NoBiometricsEnrolled
        | PromptOutcome::NoSensor
        | PromptOutcome::Unavailable => Some(LockStatus::LockedCannotPrompt),
        PromptOutcome::Success => Some(LockStatus::Unlocked),
        PromptOutcome::Cancelled
        | PromptOutcome::LockedOut
        | PromptOutcome::Failed
        | PromptOutcome::NoUi => Some(LockStatus::Locked),
        PromptOutcome::Busy => None,
    }
}

/// The values recover writes after a loss: each value still readable keeps what the person had,
/// and one that is not is written as lock on, 60 s, fallback allowed. Never the lock as off.
fn values_after_loss(snapshot: &LockSnapshot) -> LockValues {
    LockValues {
        mode: snapshot.mode.readable().unwrap_or(LockMode::Enabled),
        grace_seconds: snapshot
            .grace_seconds
            .readable()
            .unwrap_or(DEFAULT_GRACE_SECONDS),
        credential: snapshot
            .credential
            .readable()
            .unwrap_or(DeviceCredential::Allowed),
    }
}

/// The values the reset writes: off, with the grace period and the fallback at their defaults.
const fn values_after_reset() -> LockValues {
    LockValues {
        mode: LockMode::Disabled,
        grace_seconds: DEFAULT_GRACE_SECONDS,
        credential: DeviceCredential::Allowed,
    }
}

/// Whether the key of any value is gone, so only recover can fix it.
fn key_gone(snapshot: &LockSnapshot) -> bool {
    snapshot.mode.unreadable().is_some_and(is_gone)
        || snapshot.grace_seconds.unreadable().is_some_and(is_gone)
        || snapshot.credential.unreadable().is_some_and(is_gone)
}

const fn is_gone(why: gatuno_preferences::Unreadable) -> bool {
    matches!(why, gatuno_preferences::Unreadable::KeyGone)
}

/// Whether `now` is at least the grace period after `since`. A boot time lower than the one the
/// background had counts as long enough: the clock restarted, so nothing can be said.
fn lapsed(since: ElapsedRealtime, now: ElapsedRealtime, grace_seconds: u32) -> bool {
    let grace = Duration::from_secs(grace_seconds.into());
    now.since_boot()
        .checked_sub(since.since_boot())
        .is_none_or(|away| away >= grace)
}

/// Whether the first foreground of the process still owes the cold-start prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColdStart {
    Owed,
    Done,
}

/// What the lifecycle task remembers between changes.
#[derive(Debug)]
struct Tracker {
    /// The last change seen: a foreground that follows a foreground means the watch merged a
    /// background into it.
    last: Option<Lifecycle>,
    away_since: Option<ElapsedRealtime>,
    cold: ColdStart,
}

impl Inner {
    fn set_status(&self, status: LockStatus) {
        self.status.send_replace(status);
    }

    /// Publishes the cover of the status now, as of the last lifecycle change handled, which is
    /// `newly` when it is given.
    fn publish_cover(&self, newly: Option<Lifecycle>) {
        let mut handled = self.handled.lock().unwrap_or_else(PoisonError::into_inner);
        *handled = newly.or(*handled);
        let status = *self.status.borrow();
        let basis = basis_of(status, self.snapshot().state(), *handled);
        self.navigation.set_cover(cover_of(status), basis);
        drop(handled);
    }

    fn is_open(&self) -> bool {
        *self.status.borrow() == LockStatus::Unlocked
    }

    fn can_only_reset(&self) -> bool {
        *self.status.borrow() == LockStatus::LockedCannotPrompt
    }

    /// Locks an open app; a locked one stays as it is.
    fn relock(&self) {
        self.status.send_if_modified(open_to_locked);
    }

    /// Whether a prompt of this machine is open or about to open. The gate also serves the
    /// settings page, whose prompt shows while the app is unlocked: leaving during it is away.
    fn own_prompt(&self) -> bool {
        let showing = self.parts.device.prompt_showing().current() == PromptShowing::Showing;
        let asking = self.asking.load(Ordering::SeqCst) > 0;
        (showing || asking) && !self.is_open()
    }

    fn snapshot(&self) -> LockSnapshot {
        self.parts.settings.lock().get()
    }
}

fn open_to_locked(status: &mut LockStatus) -> bool {
    let open = *status == LockStatus::Unlocked;
    if open {
        *status = LockStatus::Locked;
    }
    open
}

/// Asks the gate for the prompt and applies the outcome.
async fn unlock(inner: &Inner) -> Result<(), UnlockError> {
    if inner.is_open() {
        return Ok(());
    }
    // Read again: a value that was unreadable for now may be readable.
    let snapshot = inner.parts.settings.refresh_lock();
    let outcome = inner
        .parts
        .device
        .request_prompt(fallback_of(&snapshot))
        .await;
    let _turn = inner.finishing.lock().await;
    error_of(outcome).map_or_else(|| unlocked(inner), |error| stay(inner, outcome, error))
}

/// A prompt that did not unlock. An app that something else unlocked meanwhile (a reset, another
/// request) stays unlocked: a stale failure must not cover it again.
fn stay(inner: &Inner, outcome: PromptOutcome, error: UnlockError) -> Result<(), UnlockError> {
    if let Some(status) = status_after(outcome).filter(|_| !inner.is_open()) {
        inner.set_status(status);
    }
    Err(error)
}

/// A passed prompt: values lost with their key are written again first.
fn unlocked(inner: &Inner) -> Result<(), UnlockError> {
    let snapshot = inner.parts.settings.refresh_lock();
    rewrite_lost(inner, &snapshot)?;
    inner.set_status(LockStatus::Unlocked);
    Ok(())
}

fn rewrite_lost(inner: &Inner, snapshot: &LockSnapshot) -> Result<(), UnlockError> {
    if !key_gone(snapshot) {
        return Ok(());
    }
    let written = inner.parts.settings.recover(values_after_loss(snapshot));
    written.map_err(|_| {
        tracing::warn!("the lock values could not be rewritten after a passed prompt");
        UnlockError::ValuesNotRewritten
    })
}

async fn reset(inner: &Inner) -> Result<(), ResetError> {
    let _only = inner.resetting.lock().await;
    if !inner.can_only_reset() {
        return Err(ResetError::NotCannotPrompt);
    }
    match inner.parts.sign_out.run().await {
        SignOutResult::MayRemain => Err(ResetError::SessionMayRemain),
        SignOutResult::Cleared | SignOutResult::MarkedPending => finish_reset(inner).await,
    }
}

/// The sign-out takes long and an unlock can pass meanwhile: the state is read again, with the
/// lock of what follows a prompt held, so the lock is never written off over a success. The
/// person is signed out by now, so what is left to say is that the lock is still on.
async fn finish_reset(inner: &Inner) -> Result<(), ResetError> {
    let _turn = inner.finishing.lock().await;
    let status = *inner.status.borrow();
    match status {
        LockStatus::LockedCannotPrompt => {}
        LockStatus::Unlocked => return Err(ResetError::NotCannotPrompt),
        LockStatus::Locked => return Err(ResetError::ValuesNotWritten),
    }
    switch_off(inner)
}

fn switch_off(inner: &Inner) -> Result<(), ResetError> {
    let written = inner.parts.settings.recover(values_after_reset());
    written.map_err(|_| ResetError::ValuesNotWritten)?;
    inner.set_status(LockStatus::Unlocked);
    Ok(())
}

/// Asks for the prompt on its own task: the pause the prompt causes arrives at the lifecycle
/// task meanwhile and must be read while the gate says "showing".
fn ask(inner: &Arc<Inner>) {
    inner.asking.fetch_add(1, Ordering::SeqCst);
    tokio::spawn(prompt_task(Arc::clone(inner)));
}

async fn prompt_task(inner: Arc<Inner>) {
    let answer = unlock(&inner).await;
    inner.asking.fetch_sub(1, Ordering::SeqCst);
    answer.unwrap_or_else(note_stayed);
}

fn note_stayed(error: UnlockError) {
    tracing::info!(?error, "the prompt did not unlock the app");
}

fn on_lifecycle(inner: &Arc<Inner>, tracker: &mut Tracker, lifecycle: Lifecycle) {
    match lifecycle.state {
        AppState::Background => on_background(inner, tracker, lifecycle.elapsed),
        AppState::Foreground => on_foreground(inner, tracker, lifecycle.elapsed),
    }
    tracker.last = Some(lifecycle);
}

/// A pause while the prompt shows is the prompt's own: it starts no time away.
fn on_background(inner: &Inner, tracker: &mut Tracker, since: ElapsedRealtime) {
    let own = inner.own_prompt();
    tracker.away_since = tracker.away_since.or_else(|| (!own).then_some(since));
}

fn on_foreground(inner: &Arc<Inner>, tracker: &mut Tracker, now: ElapsedRealtime) {
    let cold = std::mem::replace(&mut tracker.cold, ColdStart::Done) == ColdStart::Owed;
    let merged = merged_since(tracker, now);
    let long = tracker
        .away_since
        .take()
        .or(merged)
        .is_some_and(|since| away_is_long(inner, since, now));
    long.then(|| inner.relock());
    (cold || long).then(|| ask_when_locked(inner));
}

/// A foreground right after a foreground at another time: the watch kept only the newest value,
/// so a background happened in between. It counts as away since the last change, which fails
/// closed.
fn merged_since(tracker: &Tracker, now: ElapsedRealtime) -> Option<ElapsedRealtime> {
    tracker
        .last
        .filter(|last| last.state == AppState::Foreground && last.elapsed != now)
        .map(|last| last.elapsed)
}

fn ask_when_locked(inner: &Arc<Inner>) {
    inner.is_open().not().then(|| ask(inner));
}

/// The grace period is read from the current values at each foreground.
fn away_is_long(inner: &Inner, since: ElapsedRealtime, now: ElapsedRealtime) -> bool {
    let snapshot = inner.snapshot();
    let grace = snapshot
        .grace_seconds
        .readable()
        .unwrap_or(DEFAULT_GRACE_SECONDS);
    snapshot.state() != LockState::Disabled && lapsed(since, now, grace)
}

/// The cover is published right after, so whoever sees the change handled sees what it did.
fn handle_lifecycle(inner: &Arc<Inner>, tracker: &mut Tracker, lifecycle: Lifecycle) {
    on_lifecycle(inner, tracker, lifecycle);
    inner.publish_cover(Some(lifecycle));
}

async fn follow_lifecycle(inner: Arc<Inner>, mut watch: DeviceWatch<Lifecycle>) {
    let mut tracker = Tracker {
        last: None,
        away_since: None,
        cold: ColdStart::Owed,
    };
    handle_lifecycle(&inner, &mut tracker, watch.current());
    while let Some(value) = watch.changed().await {
        handle_lifecycle(&inner, &mut tracker, value);
    }
}

async fn follow_enabled(inner: Arc<Inner>, mut watch: gatuno_preferences::Watch<LockSnapshot>) {
    while let Some(snapshot) = watch.changed().await {
        inner.enabled.send_replace(enabled_of(snapshot.state()));
        inner.publish_cover(None);
    }
}

const fn cover_of(status: LockStatus) -> Cover {
    match status {
        LockStatus::Unlocked => Cover::Clear,
        LockStatus::Locked | LockStatus::LockedCannotPrompt => Cover::Locked,
    }
}

/// An open app with the lock off gets no cover from any lifecycle change.
fn basis_of(status: LockStatus, lock: LockState, handled: Option<Lifecycle>) -> CoverBasis {
    match (status, lock) {
        (LockStatus::Unlocked, LockState::Disabled) => CoverBasis::LockOff,
        _ => handled.map_or(CoverBasis::Unsettled, |lifecycle| CoverBasis::AsOf {
            lifecycle,
        }),
    }
}

async fn follow_cover(inner: Arc<Inner>, mut status: Watch<LockStatus>) {
    inner.publish_cover(None);
    while status.changed().await.is_some() {
        inner.publish_cover(None);
    }
}

impl LockMachine {
    /// Builds the machine on `runtime`. The status is locked when the lock is on or cannot be
    /// read; the first foreground of the process asks for the prompt once, and a process that
    /// starts without an Activity asks for none.
    #[must_use]
    pub fn start(runtime: &Handle, parts: Parts, navigation: Navigation) -> Self {
        let snapshot = parts.settings.lock().get();
        let lifecycle = parts.device.lifecycle();
        let watched = parts.settings.watch_lock();
        let inner = Arc::new(Inner {
            parts,
            status: watch::Sender::new(status_at_start(snapshot.state())),
            enabled: watch::Sender::new(enabled_of(snapshot.state())),
            finishing: Mutex::new(()),
            resetting: Mutex::new(()),
            asking: AtomicUsize::new(0),
            navigation,
            handled: std::sync::Mutex::new(None),
        });
        let status = Watch::new(inner.status.subscribe());
        let tasks = vec![
            runtime.spawn(follow_lifecycle(Arc::clone(&inner), lifecycle)),
            runtime.spawn(follow_enabled(Arc::clone(&inner), watched)),
            runtime.spawn(follow_cover(Arc::clone(&inner), status)),
        ];
        Self { inner, tasks }
    }

    /// The lock status, watchable. A late subscriber sees the current value.
    #[must_use]
    pub fn status(&self) -> Watch<LockStatus> {
        Watch::new(self.inner.status.subscribe())
    }

    /// The lock switch, watchable, for `FLAG_SECURE`.
    #[must_use]
    pub fn enabled(&self) -> Watch<LockEnabled> {
        Watch::new(self.inner.enabled.subscribe())
    }

    /// What an unlock request takes now, from the values in memory; a value that cannot be read
    /// counts as it does for the prompt.
    #[must_use]
    pub fn accepts(&self) -> UnlockAccepts {
        match fallback_of(&self.inner.snapshot()) {
            CredentialFallback::Allowed => UnlockAccepts::DeviceCredential,
            CredentialFallback::Denied => UnlockAccepts::BiometricOnly,
        }
    }

    /// The two commands, as a handle a spawned task can own.
    #[must_use]
    pub fn commands(&self) -> LockCommands {
        LockCommands {
            inner: Arc::clone(&self.inner),
        }
    }
}

/// The unlock and reset commands. Cheap to clone; it keeps the state alive, not its tasks.
#[derive(Debug, Clone)]
pub struct LockCommands {
    inner: Arc<Inner>,
}

impl LockCommands {
    /// Asks the gate for the prompt; concurrent requests share the gate's one prompt. Success
    /// unlocks. An unlocked app answers `Ok` and asks for nothing.
    ///
    /// # Errors
    ///
    /// [`UnlockError`]: the outcome of the prompt, or the failed rewrite of lost values.
    pub async fn unlock(&self) -> Result<(), UnlockError> {
        unlock(&self.inner).await
    }

    /// Signs out and writes the lock as off, for the state "locked, cannot prompt" only.
    ///
    /// # Errors
    ///
    /// [`ResetError`]; the app stays locked.
    pub async fn reset(&self) -> Result<(), ResetError> {
        reset(&self.inner).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gatuno_device::ElapsedRealtime;

    use super::lapsed;

    fn secs(seconds: u64) -> ElapsedRealtime {
        ElapsedRealtime::new(Duration::from_secs(seconds))
    }

    #[test]
    fn time_away_is_compared_with_the_grace_period_inclusively() {
        assert!(lapsed(secs(10), secs(40), 30));
        assert!(!lapsed(secs(10), secs(39), 30));
        assert!(lapsed(secs(10), secs(10), 0));
    }

    #[test]
    fn a_lower_boot_time_counts_as_long_enough() {
        assert!(lapsed(secs(500), secs(3), 900));
    }
}
