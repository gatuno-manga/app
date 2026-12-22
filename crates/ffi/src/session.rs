//! `UniFFI` bindings of the `gatuno-session` crate: the secret-store port Kotlin implements.
//!
//! Only this file declares the interface. `SecretStoreAdapter` turns it into the Rust trait of
//! `gatuno-session`, so the crates never see `UniFFI` types.

use std::sync::Arc;
#[cfg(test)]
use std::sync::{Mutex, PoisonError};

use gatuno_session::{Owner, RefreshPort, Secret, SecretId, SecretStoreError, SessionWiring};
use tokio::runtime::Handle;

use crate::gate::Gate;
use crate::init_error::InitError;
use crate::refresh_port::SystemClock;

/// The session object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Session {
    inner: Arc<gatuno_session::Session>,
    _gate: Gate,
}

impl Session {
    /// Builds the object over the persisted session. The one place `gatuno_session` is built.
    /// It runs inside the runtime of `Core`, where the refresh schedule is spawned.
    pub(crate) fn open(
        gate: Gate,
        store: Arc<dyn gatuno_session::SecretStore>,
        port: Arc<dyn RefreshPort>,
    ) -> Result<Self, InitError> {
        let wiring = SessionWiring {
            port,
            clock: Arc::new(SystemClock),
        };
        let inner = gatuno_session::Session::build(store, wiring, &Handle::current())
            .map_err(|_| InitError::SecretStoreUnavailable)?;
        Ok(Self {
            inner: Arc::new(inner),
            _gate: gate,
        })
    }

    /// The crate's object, for the crates built over it.
    pub(crate) fn inner(&self) -> Arc<gatuno_session::Session> {
        Arc::clone(&self.inner)
    }

    /// The Rust secret store over the interface the shell handed over.
    pub(crate) fn secret_store(
        inner: Arc<dyn SecretStore>,
    ) -> Arc<dyn gatuno_session::SecretStore> {
        Arc::new(SecretStoreAdapter(inner))
    }
}

/// Who owns a secret entry. One Keystore key per owner.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum SecretOwner {
    /// The tokens and the cookies.
    Session,
    /// The protected settings.
    Preferences,
}

/// The address of one entry: its owner and its name.
#[derive(Debug, Clone, uniffi::Record)]
pub struct SecretAddress {
    /// Who owns the entry.
    pub owner: SecretOwner,
    /// The name of the entry, `[a-z0-9_]+`.
    pub name: String,
}

impl From<&SecretId> for SecretAddress {
    fn from(address: &SecretId) -> Self {
        Self {
            owner: address.owner.into(),
            name: address.name.as_str().to_owned(),
        }
    }
}

/// Why the Keystore could not answer.
#[derive(Debug, Clone, Copy, thiserror::Error, uniffi::Error)]
pub enum SecretStoreFailure {
    /// A failure that may pass: the caller keeps its state and retries.
    #[error("transient")]
    Transient,
    /// The key is gone for good.
    #[error("invalidated")]
    Invalidated,
}

/// An exception the Kotlin side did not map is a transient failure, never an empty value.
impl From<uniffi::UnexpectedUniFFICallbackError> for SecretStoreFailure {
    fn from(_: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Transient
    }
}

/// The secret store the shell implements over the Android Keystore. Names are checked by Rust
/// before a call, so Kotlin only sees `[a-z0-9_]+`.
#[uniffi::export(with_foreign)]
pub trait SecretStore: Send + Sync + std::fmt::Debug {
    /// The value, or none when there is no entry.
    fn read(&self, address: SecretAddress) -> Result<Option<Vec<u8>>, SecretStoreFailure>;
    /// Stores the value, all or nothing.
    fn write(&self, address: SecretAddress, value: Vec<u8>) -> Result<(), SecretStoreFailure>;
    /// Deletes one entry; a missing entry is success.
    fn delete(&self, address: SecretAddress) -> Result<(), SecretStoreFailure>;
    /// Deletes every entry of the owner and its key.
    fn clear_owner(&self, owner: SecretOwner) -> Result<(), SecretStoreFailure>;
}

impl From<Owner> for SecretOwner {
    fn from(owner: Owner) -> Self {
        match owner {
            Owner::Session => Self::Session,
            Owner::Preferences => Self::Preferences,
        }
    }
}

impl From<SecretStoreFailure> for SecretStoreError {
    fn from(failure: SecretStoreFailure) -> Self {
        match failure {
            SecretStoreFailure::Transient => Self::Transient,
            SecretStoreFailure::Invalidated => Self::Invalidated,
        }
    }
}

/// The Rust trait over the interface Kotlin implements.
#[derive(Debug)]
struct SecretStoreAdapter(Arc<dyn SecretStore>);

impl gatuno_session::SecretStore for SecretStoreAdapter {
    fn read(&self, address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(self.0.read(address.into())?.map(Secret::new))
    }

    fn write(&self, address: &SecretId, value: &Secret) -> Result<(), SecretStoreError> {
        Ok(self.0.write(address.into(), value.expose().to_vec())?)
    }

    fn delete(&self, address: &SecretId) -> Result<(), SecretStoreError> {
        Ok(self.0.delete(address.into())?)
    }

    fn clear_owner(&self, owner: Owner) -> Result<(), SecretStoreError> {
        Ok(self.0.clear_owner(owner.into())?)
    }
}

#[cfg(test)]
#[derive(Debug)]
struct Scripted(Mutex<Result<Option<Vec<u8>>, SecretStoreFailure>>);

#[cfg(test)]
impl SecretStore for Scripted {
    fn read(&self, _: SecretAddress) -> Result<Option<Vec<u8>>, SecretStoreFailure> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    fn write(&self, _: SecretAddress, _: Vec<u8>) -> Result<(), SecretStoreFailure> {
        Ok(())
    }
    fn delete(&self, _: SecretAddress) -> Result<(), SecretStoreFailure> {
        Ok(())
    }
    fn clear_owner(&self, _: SecretOwner) -> Result<(), SecretStoreFailure> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    fn adapter(
        answer: Result<Option<Vec<u8>>, SecretStoreFailure>,
    ) -> Arc<dyn gatuno_session::SecretStore> {
        Session::secret_store(Arc::new(super::Scripted(Mutex::new(answer))))
    }

    fn read(
        adapter: &Arc<dyn gatuno_session::SecretStore>,
        address: &SecretId,
    ) -> Result<Option<Vec<u8>>, SecretStoreError> {
        adapter
            .read(address)
            .map(|found| found.map(|value| value.expose().to_vec()))
    }

    #[test]
    fn the_adapter_keeps_the_three_results_apart() {
        let name = gatuno_session::SecretName::new("token").expect("name");
        let address = SecretId::new(Owner::Session, name);
        assert_eq!(read(&adapter(Ok(None)), &address), Ok(None));
        assert_eq!(
            read(&adapter(Ok(Some(vec![1]))), &address),
            Ok(Some(vec![1]))
        );
        assert_eq!(
            read(&adapter(Err(SecretStoreFailure::Transient)), &address),
            Err(SecretStoreError::Transient)
        );
        assert_eq!(
            read(&adapter(Err(SecretStoreFailure::Invalidated)), &address),
            Err(SecretStoreError::Invalidated)
        );
    }

    #[test]
    fn an_unmapped_foreign_exception_is_transient() {
        let failure = SecretStoreFailure::from(uniffi::UnexpectedUniFFICallbackError::new("boom"));
        assert!(matches!(failure, SecretStoreFailure::Transient));
    }
}
