//! What the diagnostics need: where the log files are.

use std::fmt;
use std::path::PathBuf;

/// The log files of the app.
pub trait LogFiles: fmt::Debug + Send + Sync {
    /// Flushes the log and returns every file that holds a line, newest first. It can wait for
    /// the disk.
    fn flushed(&self) -> Vec<PathBuf>;
}
