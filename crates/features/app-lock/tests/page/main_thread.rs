//! Kotlin opens the page, reads its state and calls its commands on the main thread: none of them
//! waits for the secret store.

use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};
use std::thread;

use gatuno_app_lock::domain::{Change, Grace};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use gatuno_testkit::FakeSecretStore;

use super::rig::{LIMIT, LOCK_OFF, LOCKED, Rig, run};

/// A secret store whose writes wait while it is shut, as a slow keystore does.
#[derive(Debug, Default)]
struct SlowStore {
    inner: Arc<FakeSecretStore>,
    shut: Mutex<bool>,
    moved: Condvar,
    waits: Mutex<Option<mpsc::Sender<()>>>,
}

impl SlowStore {
    /// Shuts the store; the receiver is told when a write waits.
    fn shut(&self) -> mpsc::Receiver<()> {
        let (told, waiting) = mpsc::channel();
        *self.waits.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = true;
        waiting
    }

    fn release(&self) {
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.moved.notify_all();
    }

    fn pass(&self) {
        let told = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        // Nobody listens any more once the test has seen the first write.
        told.iter().for_each(|told| told.send(()).unwrap_or(()));
        drop(told);
        let shut = self.shut.lock().unwrap_or_else(PoisonError::into_inner);
        drop(self.moved.wait_while(shut, |shut| *shut));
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

/// Everything the main thread does with a page; `done` is told at the end.
fn main_thread(rig: &Rig, done: &mpsc::Sender<()>) {
    let page = rig.lock.open_page();
    drop(page.change(Change::Grace(Grace::Immediately)));
    drop(page.change(Change::Lock(LOCK_OFF)));
    drop(page.watch());
    assert_eq!(page.state().lock, LOCKED.mode);
    page.leave();
    page.close();
    done.send(()).expect("told");
}

#[test]
fn nothing_waits_for_a_write_to_the_secret_store() {
    run(async {
        let slow = Arc::new(SlowStore::default());
        let store: Arc<dyn SecretStore> = slow.clone();
        let rig = Arc::new(Rig::over(LOCKED, Arc::clone(&slow.inner), &store));
        let waiting = slow.shut();
        drop(
            rig.lock
                .open_page()
                .change(Change::Grace(Grace::FiveMinutes)),
        );
        waiting.recv_timeout(LIMIT).expect("the write waits");
        let (done, finished) = mpsc::channel();
        let shared = Arc::clone(&rig);
        let commands = thread::spawn(move || main_thread(&shared, &done));
        let returned = finished.recv_timeout(LIMIT);
        slow.release();
        commands.join().expect("commands");
        assert_eq!(returned, Ok(()), "a call waited");
    });
}
