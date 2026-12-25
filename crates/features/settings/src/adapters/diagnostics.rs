//! The log files over the logger of the process.

use std::path::PathBuf;

use gatuno_logging::Logging;

use crate::domain::LogFiles;

/// The files of the logger that `gatuno-ffi` installed, or none when it could not.
#[derive(Debug, Clone, Copy)]
pub struct LoggerFiles {
    logging: Option<&'static Logging>,
}

impl LoggerFiles {
    /// The files of `logging`.
    #[must_use]
    pub const fn new(logging: Option<&'static Logging>) -> Self {
        Self { logging }
    }
}

impl LogFiles for LoggerFiles {
    fn flushed(&self) -> Vec<PathBuf> {
        self.logging.map(Logging::flushed_files).unwrap_or_default()
    }
}
