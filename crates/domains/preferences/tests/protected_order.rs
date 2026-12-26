//! Reads and writes of the protected values at once: the last thing published is what is stored.

#![cfg(test)]

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use gatuno_preferences::{DeviceCredential, LockMode, LockState, LockValues, Settings, open};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use gatuno_testkit::FakeSecretStore;
use tempfile::TempDir;

/// Tells that a read has its value, and waits until the test lets it answer.
#[derive(Debug)]
struct Hold {
    has_value: Sender<()>,
    go_on: Receiver<()>,
}

impl Hold {
    fn wait(self) {
        self.has_value.send(()).expect("told");
        self.go_on.recv().expect("released");
    }
}

/// A store that can hold its next read.
#[derive(Debug, Default)]
struct HeldRead {
    inner: FakeSecretStore,
    hold: Mutex<Option<Hold>>,
}

impl HeldRead {
    fn next(&self) -> Option<Hold> {
        self.hold.lock().expect("hold").take()
    }
}

impl SecretStore for HeldRead {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        let found = self.inner.read(address);
        self.next().into_iter().for_each(Hold::wait);
        found
    }

    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        self.inner.write(address, value)
    }

    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        self.inner.delete(address)
    }

    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        self.inner.clear_owner(owner)
    }
}

/// How the lock is turned on while a read waits.
type TurnOn = fn(&Settings);

fn switch(settings: &Settings) {
    settings.set_lock_mode(LockMode::Enabled).expect("stored");
}

fn recover(settings: &Settings) {
    let values = LockValues {
        mode: LockMode::Enabled,
        grace_seconds: 60,
        credential: DeviceCredential::Allowed,
    };
    settings.recover(values).expect("stored");
}

fn run(turn_on: TurnOn, settings: &Settings, done: &Sender<()>) {
    turn_on(settings);
    done.send(()).expect("told");
}

fn a_read_does_not_undo(turn_on: TurnOn) {
    let dir = TempDir::new().expect("directory");
    let store = Arc::new(HeldRead::default());
    let settings = Arc::new(open(dir.path().join("settings.json"), store.clone()));
    let (has_value, reading) = channel();
    let (release, go_on) = channel();
    *store.hold.lock().expect("hold") = Some(Hold { has_value, go_on });
    let reader = Arc::clone(&settings);
    let refresh = thread::spawn(move || reader.refresh_lock());
    reading.recv().expect("has the old value");
    let (done, stored) = channel();
    let writer = Arc::clone(&settings);
    let change = thread::spawn(move || run(turn_on, &writer, &done));
    // With no order between the two the write ends here; with one it waits for the read.
    let ended_first = stored.recv_timeout(Duration::from_millis(200)).is_ok();
    release.send(()).expect("released");
    refresh.join().expect("refresh");
    change.join().expect("change");
    assert!(!ended_first);
    assert_eq!(settings.lock().get().state(), LockState::Enabled);
}

/// The lock state machine reads the values again while the settings page turns the lock on: what
/// it read before the write must not be published after it, or the app would act as if the lock
/// were off.
#[test]
fn a_read_that_began_before_a_write_does_not_undo_it() {
    a_read_does_not_undo(switch);
}

#[test]
fn a_read_that_began_before_a_recover_does_not_undo_it() {
    a_read_does_not_undo(recover);
}
