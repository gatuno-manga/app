//! Startup recovery and the whole-directory wipe (#552).
//!
//! [`run`] is the first step of the start order. It is a function of the config record only:
//! it reads the bootstrap file, opens no database and builds no crate. With no marker it
//! changes nothing but the trash sweep. With a marker it performs step 8 of the server change,
//! in this order:
//!
//! 1. each wiped root (store, covers, page cache, downloads, logs) moves whole to its trash
//!    sibling, and the parent directory is synced;
//! 2. the session secrets are cleared in the secret store (the protected settings stay);
//! 3. one atomic rewrite of the bootstrap file switches the URL, clears the marker, copies its
//!    landing, sets "shell clean-up pending" and leaves "clear session pending" as it was.
//!
//! Every step is idempotent (a missing source counts as done) and the URL changes last, so a
//! stop at any point is finished by the next run, and the new URL is never active while old
//! data or old secrets remain. A bootstrap file that cannot be read, or is newer than this
//! build, is not rewritten and holds no marker for recovery: the bootstrap entry reports it.
//!
//! The wipe deletes only the paths of the config record, which the app builds from its own
//! home. A record whose paths are not absolute, not siblings of their trash, not distinct, or
//! that would remove the bootstrap file or the settings file, is refused before any change.
//! Nothing follows a symlink: a link is unlinked, never entered.
//!
//! The app home is `<home>/{boot,settings,store,covers,pages,downloads,logs,*.trash}`. Every
//! path of the record must be absolute with no `.`, `..` or empty component, every root and
//! trash must be a direct child of one home, the bootstrap directory and the settings file must
//! lie inside it (and outside every root and trash), and the home must not be a symlink or the
//! filesystem root.
//!
//! Known limits: a mount point inside a wiped tree stops the delete with an error (the wipe
//! never crosses a filesystem), and so does a tree nested deeper than 256 directories. Both
//! leave the marker, so start fails with an I/O error until the tree is fixed. The permission
//! fallback only opens (adds owner access to) directories inside the tree being deleted.
//! The test seams ([`engine`]) exist with the `test-support` feature only.

use std::sync::Arc;

use crate::bootstrap::{BootstrapFile, ShellCleanup, UpdateError};
use crate::config::Config;

#[cfg(feature = "test-support")]
pub mod engine;
#[cfg(not(feature = "test-support"))]
mod engine;

/// Why recovery could not finish. The marker stays, so the next start runs it again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecoveryError {
    /// The device has no space left.
    #[error("storage full")]
    StorageFull,
    /// A file operation failed.
    #[error("input/output error")]
    InputOutput,
    /// The secret store refused or could not answer.
    #[error("secret store unavailable")]
    SecretStoreUnavailable,
}

/// The recovery step. A function of the config record only: it opens no database and builds no
/// crate. The trash sweep runs in the background and does not delay the return.
///
/// # Errors
///
/// [`RecoveryError`] when a step could not finish; the marker and the old URL stay.
pub fn run(config: &Config) -> Result<(), RecoveryError> {
    let operations: Arc<dyn engine::Operations> = Arc::new(engine::Real);
    engine::run_with(config, &operations).map(drop)
}

/// A rewrite that replaced the file without confirming it durable is a rewrite that happened.
const fn settled(error: UpdateError) -> Result<(), UpdateError> {
    match error {
        UpdateError::NotDurable => Ok(()),
        other => Err(other),
    }
}

/// The "shell clean-up pending" value and the command that clears it (#552, #573).
///
/// The value is read once, after recovery, and held for the process; the acknowledge changes
/// the file only (case (d) of #551).
#[derive(Debug, Clone)]
pub struct Cleanup {
    file: BootstrapFile,
    pending: ShellCleanup,
}

/// Why the acknowledge could not be saved. The file is as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AcknowledgeError {
    /// The rewrite of the bootstrap file failed.
    #[error("could not save")]
    CouldNotSave,
}

impl Cleanup {
    /// Reads the field from `file`. A file that cannot be read gives no pending clean-up: the
    /// bootstrap entry fails the start before anything asks.
    #[must_use]
    pub fn read(file: BootstrapFile) -> Self {
        let pending = file
            .read()
            .map_or(ShellCleanup::None, |state| state.shell_cleanup);
        Self { file, pending }
    }

    /// Whether the shell still has to clean up after a server change.
    #[must_use]
    pub const fn pending(&self) -> ShellCleanup {
        self.pending
    }

    /// One atomic rewrite clears the "shell clean-up pending" and the landing fields and
    /// nothing else. It changes no value held in memory. A rewrite that replaced the file but
    /// could not confirm it durable counts as done: the clean-up it ends is safe to repeat.
    ///
    /// # Errors
    ///
    /// [`AcknowledgeError`]; both fields are then still set.
    pub fn acknowledge(&self) -> Result<(), AcknowledgeError> {
        self.file
            .acknowledge()
            .or_else(settled)
            .map_err(|_| AcknowledgeError::CouldNotSave)
    }
}
