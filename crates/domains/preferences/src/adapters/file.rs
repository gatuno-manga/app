//! The settings file: a write is a temporary file followed by an atomic rename, so a process
//! killed during a write leaves the old file or the new one, never a partial file.

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::domain::{SettingsText, SettingsTextError};

/// The settings file at the path the config record gives.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    path: PathBuf,
}

impl SettingsFile {
    /// Wraps the path; nothing is read or created yet.
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// The temporary file of a write: the file name with `.tmp` appended, in the same directory
    /// so the rename stays on one filesystem.
    #[must_use]
    pub fn temp_path(&self) -> PathBuf {
        let mut name = OsString::from(self.path.as_os_str());
        name.push(".tmp");
        PathBuf::from(name)
    }

    /// The copy of a corrupt file: the file name with `.corrupt` appended.
    #[must_use]
    pub fn corrupt_path(&self) -> PathBuf {
        let mut name = OsString::from(self.path.as_os_str());
        name.push(".corrupt");
        PathBuf::from(name)
    }

    /// The mark of an unfinished replacement of the lock values: the file name with
    /// `.lock-rewrite` appended.
    #[must_use]
    pub fn lock_rewrite_path(&self) -> PathBuf {
        let mut name = OsString::from(self.path.as_os_str());
        name.push(".lock-rewrite");
        PathBuf::from(name)
    }

    fn store(&self, text: &str) -> std::io::Result<()> {
        make_parent(&self.path)?;
        let temp = self.temp_path();
        write_synced(&temp, text)?;
        std::fs::rename(&temp, &self.path)
    }
}

/// Not found, or a parent that is not a directory: either way no file can be there.
pub(super) fn is_absent(error: &std::io::Error) -> bool {
    matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn make_parent(path: &Path) -> std::io::Result<()> {
    path.parent().map_or(Ok(()), std::fs::create_dir_all)
}

fn write_synced(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

impl SettingsText for SettingsFile {
    fn read(&self) -> Result<Option<String>, SettingsTextError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(error) if is_absent(&error) => Ok(None),
            Err(_) => Err(SettingsTextError),
        }
    }

    fn write(&self, text: &str) -> Result<(), SettingsTextError> {
        // A leftover temporary file after a failure is overwritten by the next write.
        self.store(text).map_err(|_| SettingsTextError)
    }

    fn set_aside(&self, text: &str) -> Result<(), SettingsTextError> {
        let copy = self.corrupt_path();
        write_synced(&copy, text).map_err(|_| SettingsTextError)
    }
}
