//! The protected entries over the secret-store port, under `Owner::Preferences`, and two marks,
//! each a file of its own so it outlives the entries: one is there while they are replaced, the
//! other until the person is told that a choice went back to its default. The presence of a mark
//! is all it says.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_session::{Owner, Secret, SecretId, SecretName, SecretStore, SecretStoreError};

use super::file::is_absent;
use crate::domain::{MarkError, ProtectedFailure, ProtectedKey, ProtectedValues, Replacing};

/// The protected entries kept in the secret store.
#[derive(Debug, Clone)]
pub struct SecretProtected {
    store: Arc<dyn SecretStore>,
    mark: PathBuf,
    untold: PathBuf,
}

impl SecretProtected {
    /// Wraps the store the shell implemented; `mark` is the file that is there while the entries
    /// are replaced. The mark of a choice not told yet is beside it.
    #[must_use]
    pub fn new(store: Arc<dyn SecretStore>, mark: PathBuf) -> Self {
        let mut untold = OsString::from(mark.as_os_str());
        untold.push("-untold");
        Self {
            store,
            mark,
            untold: PathBuf::from(untold),
        }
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

fn parent(path: &Path) -> &Path {
    path.parent().unwrap_or(path)
}

/// Makes the change of an entry of the directory last, not only the file.
fn sync_directory(path: &Path) -> std::io::Result<()> {
    File::open(parent(path))?.sync_all()
}

fn create_mark(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(parent(path))?;
    File::create(path)?.sync_all()?;
    sync_directory(path)
}

/// A mark that cannot be looked at counts as there.
fn is_there(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Err(error) => !is_absent(&error),
        Ok(_) => true,
    }
}

fn replacing_of(mark: &Path) -> Replacing {
    if is_there(mark) {
        Replacing::Begun
    } else {
        Replacing::Whole
    }
}

fn remove_mark(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path)?;
    sync_directory(path)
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

    fn replacing(&self) -> Replacing {
        replacing_of(&self.mark)
    }

    fn begin_replacing(&self) -> Result<(), MarkError> {
        create_mark(&self.mark).map_err(|_| MarkError)
    }

    fn end_replacing(&self) -> Result<(), MarkError> {
        remove_mark(&self.mark).map_err(|_| MarkError)
    }

    fn replaced_untold(&self) -> bool {
        is_there(&self.untold)
    }

    fn keep_replaced(&self) -> Result<(), MarkError> {
        create_mark(&self.untold).map_err(|_| MarkError)
    }

    fn forget_replaced(&self) -> Result<(), MarkError> {
        match remove_mark(&self.untold) {
            Err(error) if !is_absent(&error) => Err(MarkError),
            _ => Ok(()),
        }
    }
}
