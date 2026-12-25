//! The logging capability crate: the `tracing` sink of every crate.
//!
//! [`Logging::build`] installs one subscriber. Every event is formatted once, redacted once
//! (`AUTH-G1`: credentials, URL query strings and what names an account, such as an id, a name
//! or an email, never reach a sink) and then handed as the same line to logcat (Android only)
//! and to a rotating file: the current file and one rotated file, each capped at
//! [`MAX_FILE_BYTES`].

// The modules are public because the crate lints forbid both `pub(crate)` and an unreachable
// `pub` in a private module; they are hidden from the documentation, and only the items
// re-exported below are the API.
#[doc(hidden)]
pub mod address;
#[doc(hidden)]
pub mod file_sink;
#[doc(hidden)]
pub mod keyed;
#[doc(hidden)]
pub mod logcat;
#[doc(hidden)]
pub mod pipeline;
#[doc(hidden)]
pub mod redact;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use thiserror::Error;
use tracing::Level;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::{Layer, Registry};

use file_sink::FileSink;
pub use file_sink::{MAX_FILE_BYTES, MAX_FILES};
use pipeline::Pipeline;

/// Where a redacted line goes.
pub trait LineSink: Send + Sync {
    /// Writes one scrubbed line. It never fails the caller: a sink that cannot write drops the
    /// line.
    fn write(&self, level: Level, line: &str);
}

/// The most verbose level that reaches the sinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    /// Errors only.
    Error,
    /// Warnings and errors.
    Warn,
    /// Information and above.
    Info,
    /// Debug and above.
    Debug,
    /// Everything.
    Trace,
}

impl From<LogLevel> for LevelFilter {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Error => Self::ERROR,
            LogLevel::Warn => Self::WARN,
            LogLevel::Info => Self::INFO,
            LogLevel::Debug => Self::DEBUG,
            LogLevel::Trace => Self::TRACE,
        }
    }
}

/// Why [`Logging::build`] failed.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LoggingError {
    /// A subscriber is already installed in this process: the sinks were not installed twice.
    #[error("a logging subscriber is already installed")]
    AlreadyInstalled,
}

/// The logging capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Logging {
    /// The log directory the file sink writes to.
    dir: PathBuf,
    /// The file sink, for the export to flush.
    file: Arc<FileSink>,
}

impl Logging {
    /// Installs the sinks once: logcat on Android and the rotating file in `log_dir`, which is
    /// created when it is missing (a server change moves it to the trash). A failure to create
    /// it does not fail the build; the file sink tries again at each write.
    ///
    /// # Errors
    ///
    /// [`LoggingError::AlreadyInstalled`] when a subscriber is already installed; nothing is
    /// installed then.
    pub fn build(log_dir: &Path, level: LogLevel) -> Result<Self, LoggingError> {
        let file = Arc::new(FileSink::new(log_dir, MAX_FILE_BYTES));
        let subscriber = subscriber(level.into(), sinks(&file));
        tracing::subscriber::set_global_default(subscriber)
            .map_err(|_| LoggingError::AlreadyInstalled)?;
        Ok(Self {
            dir: log_dir.to_path_buf(),
            file,
        })
    }

    /// Flushes the log and returns the files that hold a line, newest first: the current one,
    /// then the rotated one. The log export hands them to another app (`SET-C14`). It can wait
    /// for the disk, so it is not for the main thread.
    #[must_use]
    pub fn flushed_files(&self) -> Vec<PathBuf> {
        self.file.flushed_files()
    }

    /// The log files that exist, the rotated one first and the current one last.
    #[must_use]
    pub fn log_files(&self) -> Vec<PathBuf> {
        FileSink::files(&self.dir)
    }
}

/// The sinks of a build: logcat when there is one, then the file.
fn sinks(file: &Arc<FileSink>) -> Vec<Box<dyn LineSink>> {
    let mut sinks: Vec<Box<dyn LineSink>> = logcat::sink().into_iter().collect();
    sinks.push(Box::new(Arc::clone(file)));
    sinks
}

/// The subscriber over the sinks, filtered at `level`.
fn subscriber(level: LevelFilter, sinks: Vec<Box<dyn LineSink>>) -> impl tracing::Subscriber {
    Registry::default().with(Pipeline::new(sinks).with_filter(level))
}

#[cfg(test)]
mod sink_tests;

#[cfg(test)]
mod tests {
    use super::{LogLevel, Logging, LoggingError};

    #[test]
    fn a_second_build_installs_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let first = Logging::build(dir.path(), LogLevel::Info);
        let second = Logging::build(dir.path(), LogLevel::Info);
        // Another test in this process may have installed one; at most one build succeeds.
        assert!(first.is_ok() || second.is_err());
        assert_eq!(second.unwrap_err(), LoggingError::AlreadyInstalled);
    }

    #[test]
    fn build_creates_a_missing_directory() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("a").join("logs");
        drop(Logging::build(&missing, LogLevel::Info));
        assert!(missing.is_dir());
    }
}
