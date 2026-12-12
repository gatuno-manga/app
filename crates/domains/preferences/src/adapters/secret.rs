//! The protected entries over the secret-store port, under `Owner::Preferences`.

use std::sync::Arc;

use gatuno_session::{Owner, Secret, SecretId, SecretName, SecretStore, SecretStoreError};

use crate::domain::{ProtectedFailure, ProtectedKey, ProtectedValues};

/// The protected entries kept in the secret store.
#[derive(Debug, Clone)]
pub struct SecretProtected {
    store: Arc<dyn SecretStore>,
}

impl SecretProtected {
    /// Wraps the store the shell implemented.
    #[must_use]
    pub fn new(store: Arc<dyn SecretStore>) -> Self {
        Self { store }
    }

    /// The address of the entry. The names are constants that satisfy `SecretName`; a name that
    /// did not would read as a lost key, never as a default.
    fn address(key: ProtectedKey) -> Result<SecretId, ProtectedFailure> {
        let name = match key {
            ProtectedKey::LockMode => "lock_mode",
            ProtectedKey::GraceSeconds => "lock_grace_seconds",
            ProtectedKey::DeviceCredential => "lock_device_credential",
        };
        SecretName::new(name)
            .map(|valid| SecretId::new(Owner::Preferences, valid))
            .map_err(|_| ProtectedFailure::KeyGone)
    }
}

const fn failure(error: SecretStoreError) -> ProtectedFailure {
    match error {
        SecretStoreError::Transient => ProtectedFailure::Transient,
        SecretStoreError::Invalidated => ProtectedFailure::KeyGone,
    }
}

/// A value that is not valid text cannot be trusted: it counts as a lost key.
fn text_of(secret: &Secret) -> Result<String, ProtectedFailure> {
    String::from_utf8(secret.expose().to_vec()).map_err(|_| ProtectedFailure::KeyGone)
}

impl ProtectedValues for SecretProtected {
    fn read(&self, key: ProtectedKey) -> Result<Option<String>, ProtectedFailure> {
        let found = self.store.read(&Self::address(key)?).map_err(failure)?;
        found.map(|secret| text_of(&secret)).transpose()
    }

    fn write(&self, key: ProtectedKey, text: &str) -> Result<(), ProtectedFailure> {
        let secret = Secret::new(text.as_bytes().to_vec());
        self.store
            .write(&Self::address(key)?, &secret)
            .map_err(failure)
    }

    fn clear(&self) -> Result<(), ProtectedFailure> {
        self.store.clear_owner(Owner::Preferences).map_err(failure)
    }
}
