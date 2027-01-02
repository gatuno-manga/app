//! A scripted in-memory fake of the `gatuno-session` secret store (#383).
//!
//! Use it from a `tests/` directory only (see the README): an in-file `#[cfg(test)]` module links
//! a second copy of the trait.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};

#[derive(Debug, Default, Clone, Copy)]
enum KeyState {
    #[default]
    Intact,
    Lost,
    Jammed,
}

#[derive(Debug, Default)]
struct OwnerState {
    entries: HashMap<String, Vec<u8>>,
    transient_calls: usize,
    key: KeyState,
    fail_writes: usize,
}

/// Uses up one scripted transient failure, if there is one.
fn take(counter: &mut usize) -> Result<(), SecretStoreError> {
    counter.checked_sub(1).map_or(Ok(()), |left| {
        *counter = left;
        Err(SecretStoreError::Transient)
    })
}

const fn key_ok(key: KeyState) -> Result<(), SecretStoreError> {
    match key {
        KeyState::Intact => Ok(()),
        KeyState::Lost => Err(SecretStoreError::Invalidated),
        KeyState::Jammed => Err(SecretStoreError::Transient),
    }
}

impl OwnerState {
    /// Applies the scripted failures common to every call.
    fn gate(&mut self) -> Result<(), SecretStoreError> {
        take(&mut self.transient_calls)?;
        key_ok(self.key)
    }

    fn lose_key(&mut self) {
        self.key = KeyState::Lost;
        self.entries.clear();
    }

    fn read(&mut self, name: &str) -> Result<Option<Secret>, SecretStoreError> {
        self.gate()?;
        Ok(self.entries.get(name).cloned().map(Secret::new))
    }

    fn write(&mut self, name: &str, value: &Secret) -> Result<(), SecretStoreError> {
        self.gate()?;
        take(&mut self.fail_writes)?;
        self.entries
            .insert(name.to_owned(), value.expose().to_vec());
        Ok(())
    }

    fn delete(&mut self, name: &str) -> Result<(), SecretStoreError> {
        self.gate()?;
        self.entries.remove(name);
        Ok(())
    }

    fn clear(&mut self) -> Result<(), SecretStoreError> {
        take(&mut self.transient_calls)?;
        self.entries.clear();
        self.key = KeyState::Intact;
        Ok(())
    }
}

/// An in-memory [`SecretStore`] that tests script per owner.
#[derive(Debug, Default)]
pub struct FakeSecretStore {
    owners: Mutex<HashMap<&'static str, OwnerState>>,
}

impl FakeSecretStore {
    /// An empty store with nothing scripted.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn with_owner<T>(&self, owner: Owner, action: impl FnOnce(&mut OwnerState) -> T) -> T {
        let mut owners = self.owners.lock().unwrap_or_else(PoisonError::into_inner);
        action(owners.entry(owner.as_str()).or_default())
    }

    /// The next `calls` calls for the owner, of any kind, fail with `Transient`.
    pub fn fail_next_calls_transient(&self, owner: Owner, calls: usize) {
        self.with_owner(owner, |state| state.transient_calls = calls);
    }

    /// Invalidates the owner's key: its entries are lost and every call fails with `Invalidated`
    /// until `clear_owner`.
    pub fn invalidate(&self, owner: Owner) {
        self.with_owner(owner, OwnerState::lose_key);
    }

    /// Makes the owner's key fail at every use with `Transient`, which the store cannot tell from a
    /// failure that passes; only `clear_owner` ends it.
    pub fn jam(&self, owner: Owner) {
        self.with_owner(owner, |state| state.key = KeyState::Jammed);
    }

    /// The next `writes` writes for the owner fail with `Transient` and store nothing.
    pub fn fail_next_writes(&self, owner: Owner, writes: usize) {
        self.with_owner(owner, |state| state.fail_writes = writes);
    }

    /// How many entries the owner holds.
    #[must_use]
    pub fn entry_count(&self, owner: Owner) -> usize {
        self.with_owner(owner, |state| state.entries.len())
    }
}

impl SecretStore for FakeSecretStore {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        let name = address.name.as_str();
        self.with_owner(address.owner, |state| state.read(name))
    }

    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        let name = address.name.as_str();
        self.with_owner(address.owner, |state| state.write(name, value))
    }

    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        let name = address.name.as_str();
        self.with_owner(address.owner, |state| state.delete(name))
    }

    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        self.with_owner(owner, OwnerState::clear)
    }
}
