//! A secret store that takes its time.

use std::sync::{Arc, Condvar, Mutex, PoisonError, mpsc};

use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use gatuno_testkit::FakeSecretStore;

/// A secret store whose reads and writes wait while it is shut, as a slow keystore does.
#[derive(Debug, Default)]
pub struct SlowStore {
    /// The store behind it, which a test scripts.
    pub inner: Arc<FakeSecretStore>,
    shut: Mutex<bool>,
    moved: Condvar,
    waits: Mutex<Option<mpsc::Sender<()>>>,
}

impl SlowStore {
    /// Shuts the store; the receiver is told when a call waits.
    pub fn shut(&self) -> mpsc::Receiver<()> {
        let (told, waiting) = mpsc::channel();
        *self.waits.lock().unwrap_or_else(PoisonError::into_inner) = Some(told);
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = true;
        waiting
    }

    /// Opens the store again.
    pub fn release(&self) {
        *self.shut.lock().unwrap_or_else(PoisonError::into_inner) = false;
        self.moved.notify_all();
    }

    fn pass(&self) {
        let told = self.waits.lock().unwrap_or_else(PoisonError::into_inner);
        // Nobody listens any more once the test has seen the first call.
        told.iter().for_each(|told| told.send(()).unwrap_or(()));
        drop(told);
        let shut = self.shut.lock().unwrap_or_else(PoisonError::into_inner);
        drop(self.moved.wait_while(shut, |shut| *shut));
    }
}

impl SecretStore for SlowStore {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        self.pass();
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
