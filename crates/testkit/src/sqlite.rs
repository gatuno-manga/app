use std::fs::File;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::TestkitError;

/// An empty SQLite database file inside a temporary directory.
///
/// The fixture only hands out the path, so the store crate stays free to pick
/// its own driver. The directory and everything in it is removed on drop.
#[derive(Debug)]
pub struct TempSqlite {
    dir: TempDir,
    path: PathBuf,
}

impl TempSqlite {
    /// Creates the directory and an empty database file in it.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the directory or file cannot be created.
    pub fn new() -> Result<Self, TestkitError> {
        let dir = TempDir::new()?;
        let path = dir.path().join("gatuno-test.db");
        File::create(&path)?;
        Ok(Self { dir, path })
    }

    /// Path of the database file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The temporary directory holding the database, for sidecar files.
    #[must_use]
    pub fn dir(&self) -> &Path {
        self.dir.path()
    }
}
