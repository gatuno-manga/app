//! A replacement of the lock values that stops after any of its steps leaves the lock on, for this
//! process and for the next one.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gatuno_preferences::{
    DeviceCredential, LockChoices, LockMode, LockState, LockValues, PreferencesError,
    ProtectedRead, SecretProtected, Settings, SettingsFile, Unreadable, open,
};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use gatuno_testkit::FakeSecretStore;
use tempfile::TempDir;

/// A store that takes a number of changes and then no more, as when the process ends there.
#[derive(Debug, Default)]
struct Stopping {
    inner: FakeSecretStore,
    left: AtomicUsize,
}

impl Stopping {
    fn step(&self) -> Result<(), SecretStoreError> {
        let one_less = |left: usize| left.checked_sub(1);
        let taken = self
            .left
            .fetch_update(Ordering::SeqCst, Ordering::SeqCst, one_less);
        taken.map(drop).map_err(|_| SecretStoreError::Transient)
    }

    fn stop_after(&self, steps: usize) {
        self.left.store(steps, Ordering::SeqCst);
    }
}

impl SecretStore for Stopping {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        self.inner.read(address)
    }

    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        self.step()?;
        self.inner.write(address, value)
    }

    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        self.step()?;
        self.inner.delete(address)
    }

    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        self.step()?;
        self.inner.clear_owner(owner)
    }
}

struct Rig {
    dir: TempDir,
    store: Arc<Stopping>,
}

#[derive(Debug, Clone, Copy)]
enum Key {
    Kept,
    Lost,
    /// It fails at every use, and the store takes that for a failure that passes.
    Jammed,
}

fn lose(store: &Stopping, key: Key) {
    match key {
        Key::Kept => {}
        Key::Lost => store.inner.invalidate(Owner::Preferences),
        Key::Jammed => store.inner.jam(Owner::Preferences),
    }
}

const LOCKED: LockState = LockState::StillLocked(Unreadable::KeyGone);

impl Rig {
    /// The lock on, for a biometric alone, with its key kept or lost.
    fn new(key: Key) -> Self {
        let rig = Self {
            dir: TempDir::new().expect("directory"),
            store: Arc::default(),
        };
        rig.store.stop_after(usize::MAX);
        let settings = rig.process();
        settings.set_lock_mode(LockMode::Enabled).expect("on");
        let denied = settings.set_device_credential(DeviceCredential::Denied);
        denied.expect("credential");
        lose(&rig.store, key);
        rig
    }

    fn file(&self) -> PathBuf {
        self.dir.path().join("settings.json")
    }

    /// What a new process reads.
    fn process(&self) -> Settings {
        open(self.file(), self.store.clone())
    }
}

const fn values(mode: LockMode) -> LockValues {
    LockValues {
        mode,
        grace_seconds: 60,
        credential: DeviceCredential::Denied,
    }
}

/// Stops a replacement after `steps` changes of the store and checks both processes; answers
/// whether it was complete.
fn stopped_after(steps: usize, key: Key, mode: LockMode) -> bool {
    let rig = Rig::new(key);
    let before = rig.process();
    rig.store.stop_after(steps);
    if before.recover(values(mode)).is_ok() {
        return true;
    }
    rig.store.stop_after(usize::MAX);
    let after = rig.process();
    for settings in [&before, &after] {
        assert_eq!(settings.lock().get().state(), LOCKED, "{steps} {key:?}");
        assert_eq!(settings.refresh_lock().state(), LOCKED, "{steps} {key:?}");
    }
    // One value alone does not end it; the whole replacement does.
    let alone = after.set_lock_mode(LockMode::Disabled);
    assert_eq!(alone, Err(PreferencesError::ProtectedKeyGone));
    after.recover(values(mode)).expect("repeated");
    let read = rig.process().lock().get();
    assert_eq!(read.mode, ProtectedRead::Value(mode));
    assert_eq!(
        read.credential,
        ProtectedRead::Value(DeviceCredential::Denied)
    );
    false
}

#[test]
fn a_replacement_stopped_after_any_step_leaves_the_lock_on() {
    for mode in [LockMode::Enabled, LockMode::Disabled] {
        let kept = (0..10).find(|steps| stopped_after(*steps, Key::Kept, mode));
        assert_eq!(kept, Some(3), "three values are written over");
        // The write that finds the lost key, the deletion, three writes.
        let lost = (0..10).find(|steps| stopped_after(*steps, Key::Lost, mode));
        assert_eq!(lost, Some(5));
    }
}

/// Stops a replacement with the defaults after `steps` changes of the store and completes it.
fn told_after_a_stop(steps: usize, key: Key) {
    let reset = LockValues {
        credential: DeviceCredential::Allowed,
        ..values(LockMode::Enabled)
    };
    let rig = Rig::new(key);
    rig.store.stop_after(steps);
    let ended = rig.process().recover(reset);
    rig.store.stop_after(usize::MAX);
    let after = rig.process();
    if ended.is_err() {
        assert_eq!(after.lock_choices().get(), LockChoices::Replaced);
        after.recover(reset).expect("repeated");
    }
    let told = rig.process().lock_choices().get();
    assert_eq!(told, LockChoices::Replaced, "{steps} {key:?}");
}

/// The values written before the stop are read as choices afterwards, so what is to be told is
/// kept before the first of them.
#[test]
fn a_replacement_stopped_after_any_step_is_still_to_be_told() {
    for steps in 0..STEPS {
        told_after_a_stop(steps, Key::Kept);
        told_after_a_stop(steps, Key::Lost);
    }
}

#[test]
fn a_replacement_stopped_after_its_last_write_leaves_the_lock_on() {
    let rig = Rig::new(Key::Kept);
    rig.process()
        .recover(values(LockMode::Disabled))
        .expect("off");
    assert_eq!(rig.process().lock().get().state(), LockState::Disabled);
    // The mark is removed last, so a process that ended just before that left it.
    std::fs::write(rig.dir.path().join("settings.json.lock-rewrite"), "").expect("mark");
    assert_eq!(rig.process().lock().get().state(), LOCKED);
}

#[test]
fn a_replacement_that_cannot_be_marked_touches_nothing() {
    let rig = Rig::new(Key::Kept);
    let settings = rig.process();
    let mark = rig.dir.path().join("settings.json.lock-rewrite");
    std::fs::create_dir(&mark).expect("in the way");
    let refused = settings.recover(values(LockMode::Disabled));
    assert_eq!(refused, Err(PreferencesError::FileWrite));
    std::fs::remove_dir(&mark).expect("out of the way");
    assert_eq!(rig.process().lock().get().state(), LockState::Enabled);
}

#[test]
fn a_replacement_that_fails_before_a_readable_value_keeps_it() {
    let rig = Rig::new(Key::Kept);
    rig.store.stop_after(0);
    let failed = rig.process().recover(values(LockMode::Enabled));
    failed.expect_err("stopped");
    let read = rig.process().lock().get();
    assert_eq!(
        read.credential,
        ProtectedRead::Value(DeviceCredential::Denied)
    );
}

#[test]
fn a_key_that_fails_at_every_use_is_replaced_at_once_when_the_lock_is_turned_off() {
    let rig = Rig::new(Key::Jammed);
    rig.process()
        .recover(values(LockMode::Disabled))
        .expect("off");
    assert_eq!(rig.process().lock().get().state(), LockState::Disabled);
}

#[test]
fn a_key_that_fails_at_every_use_is_replaced_by_the_second_rewrite_that_keeps_the_lock_on() {
    let rig = Rig::new(Key::Jammed);
    let first = rig.process().recover(values(LockMode::Enabled));
    assert_eq!(first, Err(PreferencesError::ProtectedTransient));
    assert_eq!(rig.process().lock().get().state(), LOCKED);
    rig.process()
        .recover(values(LockMode::Enabled))
        .expect("the second starts anew");
    assert_eq!(rig.process().lock().get().state(), LockState::Enabled);
}

const MODES: [LockMode; 2] = [LockMode::Enabled, LockMode::Disabled];

/// The most changes of the store one replacement makes: the first write, the deletion, three more.
const STEPS: usize = 5;

/// A process that stops its replacement after `steps` changes of the store.
fn stop_one(rig: &Rig, (steps, mode): (usize, LockMode)) {
    rig.store.stop_after(steps);
    // How it ended does not matter here.
    rig.process().recover(values(mode)).unwrap_or_default();
    rig.store.stop_after(usize::MAX);
}

/// After `attempts` that stopped, a store that works under a new key lets both ways out through.
fn has_a_way_out(key: Key, attempts: &[(usize, LockMode)], wanted: LockMode) {
    let rig = Rig::new(key);
    for attempt in attempts {
        stop_one(&rig, *attempt);
    }
    let again = || rig.process().recover(values(wanted));
    let done = again().or_else(|_| again());
    assert_eq!(done, Ok(()), "{key:?} {attempts:?} {wanted:?}");
    let read = rig.process().lock().get();
    assert_eq!(read.mode, ProtectedRead::Value(wanted));
}

#[test]
fn no_order_of_failures_takes_the_way_out() {
    let attempts = MODES.map(|mode| (0..=STEPS).map(move |steps| (steps, mode)));
    let attempts: Vec<_> = attempts.into_iter().flatten().collect();
    let pairs = attempts
        .iter()
        .flat_map(|first| attempts.iter().map(move |second| [*first, *second]));
    let keys = [Key::Kept, Key::Lost, Key::Jammed];
    let cases = pairs.flat_map(|pair| keys.map(|key| (key, pair)));
    for (key, pair) in cases {
        has_a_way_out(key, &pair, LockMode::Enabled);
        has_a_way_out(key, &pair, LockMode::Disabled);
    }
}

/// A mark nobody can look at: the directory it is in leads to itself.
#[test]
fn a_mark_that_cannot_be_looked_at_counts_as_a_replacement_that_did_not_end() {
    let rig = Rig::new(Key::Kept);
    let circle = rig.dir.path().join("circle");
    std::os::unix::fs::symlink(&circle, &circle).expect("link");
    let protected = SecretProtected::new(rig.store.clone(), circle.join("mark"));
    let settings = Settings::new(Arc::new(SettingsFile::new(rig.file())), Arc::new(protected));
    assert_eq!(settings.lock().get().state(), LOCKED);
}
