//! A replacement of the lock values that stops after any of its steps leaves the lock on, for this
//! process and for the next one.

#![cfg(test)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gatuno_preferences::{
    DeviceCredential, LockMode, LockState, LockValues, PreferencesError, ProtectedRead, Settings,
    Unreadable, open,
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
}

fn lose(store: &Stopping, key: Key) {
    match key {
        Key::Kept => {}
        Key::Lost => store.inner.invalidate(Owner::Preferences),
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
