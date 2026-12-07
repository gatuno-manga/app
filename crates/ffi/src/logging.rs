//! `UniFFI` bindings of the `gatuno-logging` crate.

use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// The most verbose level that reaches the log sinks.
#[derive(Debug, Clone, Copy, uniffi::Enum)]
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

impl From<LogLevel> for gatuno_logging::LogLevel {
    fn from(level: LogLevel) -> Self {
        match level {
            LogLevel::Error => Self::Error,
            LogLevel::Warn => Self::Warn,
            LogLevel::Info => Self::Info,
            LogLevel::Debug => Self::Debug,
            LogLevel::Trace => Self::Trace,
        }
    }
}

/// Why the sinks could not be installed.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum LoggingError {
    /// The sinks are already installed in this process.
    #[error("the log sinks are already installed")]
    AlreadyInstalled,
}

impl From<gatuno_logging::LoggingError> for LoggingError {
    fn from(error: gatuno_logging::LoggingError) -> Self {
        match error {
            gatuno_logging::LoggingError::AlreadyInstalled => Self::AlreadyInstalled,
        }
    }
}

/// The `logging` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
///
/// `Core` builds it inert. The startup sequence calls `install` once the config record is
/// read (#380), and until then there are no log files to report.
#[derive(Debug, uniffi::Object)]
pub struct Logging {
    /// The crate's object, set by `install`.
    installed: Mutex<Option<gatuno_logging::Logging>>,
}

impl Logging {
    /// Builds the object without installing any sink.
    pub(crate) const fn build() -> Self {
        Self {
            installed: Mutex::new(None),
        }
    }
}

#[uniffi::export]
impl Logging {
    /// Installs logcat and the rotating file in `log_dir`, creating the directory when it is
    /// missing.
    ///
    /// # Errors
    ///
    /// `AlreadyInstalled` when the sinks are already installed in this process.
    pub fn install(&self, log_dir: &str, level: LogLevel) -> Result<(), LoggingError> {
        let logging = gatuno_logging::Logging::build(Path::new(log_dir), level.into())?;
        *self
            .installed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(logging);
        Ok(())
    }

    /// The paths of the log files that exist, the rotated one first and the current one last,
    /// for the export (#425) and the init-error screen (#564). Empty before `install`.
    #[must_use]
    pub fn log_files(&self) -> Vec<String> {
        self.installed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(gatuno_logging::Logging::log_files)
            .unwrap_or_default()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Logging;

    #[test]
    fn an_inert_object_has_no_log_files() {
        assert!(Logging::build().log_files().is_empty());
    }
}
