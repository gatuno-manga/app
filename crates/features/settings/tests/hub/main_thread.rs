//! Kotlin opens the screen, reads its state and calls its commands on the main thread: none of
//! them waits for a write to the settings file or to the secret store, nor for the database.

use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};

use gatuno_core::ServerAddress;
use gatuno_preferences::Theme;
use gatuno_session::{Cookies, Owner, Secret, SecretId, SecretStore, SecretStoreError};
use gatuno_settings::domain::Change;
use gatuno_testkit::{FakeSecretStore, RefusedPort};
use tempfile::TempDir;

use super::rig::{ANA, LIMIT, Outcome, Rig, offline, real};

/// A secret store whose writes wait while it is shut, as a slow Keystore does.
#[derive(Debug, Default)]
struct SlowStore {
    inner: FakeSecretStore,
    shut: Mutex<bool>,
    moved: Condvar,
    waiting: Mutex<Option<mpsc::Sender<()>>>,
}

impl SlowStore {
    /// Shuts the store; the receiver is told when a write waits.
    fn shut(&self) -> mpsc::Receiver<()> {
        let (told, waiting) = mpsc::channel();
        *self.waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = true;
        waiting
    }

    fn release(&self) {
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.moved.notify_all();
    }

    fn pass(&self) {
        let told = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        // Nobody listens any more once the test has seen the first write.
        told.iter().for_each(|told| told.send(()).unwrap_or(()));
        drop(told);
        let open = self.moved.wait_while(
            self.shut.lock().unwrap_or_else(PoisonError::into_inner),
            |shut| *shut,
        );
        drop(open.unwrap_or_else(PoisonError::into_inner));
    }
}

impl SecretStore for SlowStore {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        self.inner.read(address)
    }

    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        self.pass();
        self.inner.write(address, value)
    }

    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        self.inner.delete(address)
    }

    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        self.inner.clear_owner(owner)
    }
}

/// Everything the main thread does with a screen.
fn main_thread(rig: &Rig) {
    let screen = rig.settings.open_hub();
    drop(screen.write(Change::Theme(Theme::Dark)));
    drop(screen.watch());
    drop(screen.state());
    screen.close();
}

/// Runs [`main_thread`] on a thread of its own, which must end in time. `release` is
/// called before the thread is joined, so a failure does not hang the test.
fn returns(rig: &Arc<Rig>, release: impl FnOnce()) {
    let (done, finished) = mpsc::channel();
    let shared = Arc::clone(rig);
    let commands = std::thread::spawn(move || {
        main_thread(&shared);
        done.send(()).expect("told");
    });
    let returned = finished.recv_timeout(LIMIT);
    release();
    commands.join().expect("commands");
    assert_eq!(returned, Ok(()), "a call waited");
}

#[test]
fn nothing_waits_for_a_write_to_the_settings_file() {
    real(async {
        let (_port, rig) = offline(Some(ANA));
        let rig = Arc::new(rig);
        let held = rig.hold();
        drop(rig.settings.open_hub().write(Change::Theme(Theme::Light)));
        held.runs();
        returns(&rig, || held.end(Outcome::Stores));
    });
}

#[test]
fn nothing_waits_for_a_write_to_the_secret_store() {
    real(async {
        let secrets = Arc::new(SlowStore::default());
        let port = RefusedPort::bind().expect("port");
        let directory = TempDir::new().expect("directory");
        let rig = Rig::over(&port.uri(), Some(ANA), (secrets.clone(), directory));
        let rig = Arc::new(rig);
        let writing = secrets.shut();
        let session = Arc::clone(&rig.session);
        let address = ServerAddress::new(&port.uri()).expect("address");
        let jar = Cookies::new(address.origin().clone(), Secret::new(b"jar".to_vec()));
        let write = std::thread::spawn(move || session.store_cookies(jar));
        writing.recv_timeout(LIMIT).expect("the write waits");
        returns(&rig, || secrets.release());
        write.join().expect("write").expect("stored");
    });
}

#[test]
fn nothing_waits_for_the_database() {
    real(async {
        let (_port, rig) = offline(Some(ANA));
        let rig = Arc::new(rig);
        let database = Arc::clone(&rig.database);
        let busy = database.connection();
        returns(&rig, || drop(busy));
    });
}
