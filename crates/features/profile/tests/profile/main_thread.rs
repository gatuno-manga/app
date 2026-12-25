//! Kotlin opens the screen, reads its state and sends its command on the main thread: none of
//! them waits for a write to the secret store, nor for the database.

use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::time::Duration;

use gatuno_account::ImageKind;
use gatuno_core::ServerAddress;
use gatuno_profile::domain::Admission;
use gatuno_session::{Cookies, Owner, Secret, SecretId, SecretStore, SecretStoreError};
use gatuno_testkit::{FakeSecretStore, RefusedPort};

use super::rig::{ANA, PNG, Rig, picked, real, store};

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
    let file = picked(PNG);
    let screen = rig.profile.open();
    // Lets the refresh reach its read of the scope, which does wait.
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(file.upload(&screen, ImageKind::Avatar), Admission::Started);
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
    let returned = finished.recv_timeout(Duration::from_secs(10));
    release();
    commands.join().expect("commands");
    assert_eq!(returned, Ok(()), "a call waited");
}

#[test]
fn nothing_waits_for_a_write_to_the_secret_store() {
    real(async {
        let secrets = Arc::new(SlowStore::default());
        let port = RefusedPort::bind().expect("port");
        let shared: Arc<dyn SecretStore> = secrets.clone();
        let rig = Arc::new(Rig::over(&port.uri(), &store(), (Some(ANA), shared)));
        let writing = secrets.shut();
        let session = Arc::clone(&rig.session);
        let address = ServerAddress::new(&port.uri()).expect("address");
        let jar = Cookies::new(address.origin().clone(), Secret::new(b"jar".to_vec()));
        let write = std::thread::spawn(move || session.store_cookies(jar));
        let soon = Duration::from_secs(10);
        writing.recv_timeout(soon).expect("the write waits");
        returns(&rig, || secrets.release());
        write.join().expect("write").expect("stored");
    });
}

#[test]
fn nothing_waits_for_the_database() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let database = store();
        let secrets = Arc::new(FakeSecretStore::new());
        let rig = Arc::new(Rig::over(&port.uri(), &database, (Some(ANA), secrets)));
        let busy = database.connection();
        returns(&rig, || drop(busy));
    });
}
