//! The diagnostics of the about page: the log files to share or open (`SET-C14`).

use std::path::PathBuf;
use std::sync::Arc;

use crate::domain::LogFiles;

/// The diagnostics object of one about page. It holds no state and reads no network.
#[derive(Debug, Clone)]
pub struct Diagnostics {
    logs: Arc<dyn LogFiles>,
}

impl Diagnostics {
    /// The diagnostics over the log files.
    #[must_use]
    pub fn new(logs: Arc<dyn LogFiles>) -> Self {
        Self { logs }
    }

    /// Flushes the log and returns its files, newest first; none when nothing was logged. The
    /// files hold what the logger wrote and nothing is added. It can wait for the disk.
    #[must_use]
    pub fn log_files(&self) -> Vec<PathBuf> {
        self.logs.flushed()
    }
}
