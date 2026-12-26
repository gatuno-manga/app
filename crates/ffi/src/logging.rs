//! `UniFFI` bindings of the `gatuno-logging` crate.

use std::path::Path;
use std::sync::OnceLock;

use gatuno_logging::LogLevel;

use crate::gate::Gate;

/// The installed sinks. A process installs them once, so a `Core` built after a failed start
/// reuses the ones of the first.
static INSTALLED: OnceLock<gatuno_logging::Logging> = OnceLock::new();

const fn level() -> LogLevel {
    if cfg!(debug_assertions) {
        return LogLevel::Debug;
    }
    LogLevel::Info
}

fn install_once(log_dir: &Path, level: LogLevel) {
    // The only error is "already installed", which is what a retry finds.
    if let Ok(logging) = gatuno_logging::Logging::build(log_dir, level) {
        drop(INSTALLED.set(logging));
    }
}

/// The `logging` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Logging {
    installed: Option<&'static gatuno_logging::Logging>,
    _gate: Gate,
}

impl Logging {
    /// Installs logcat and the rotating file in `log_dir`, at Debug in a debug build and Info
    /// otherwise. A second call changes nothing.
    pub(crate) fn install(log_dir: &Path) {
        install_once(log_dir, level());
    }

    /// Builds the object over the installed sinks; [`Logging::install`] has run by then.
    pub(crate) fn build(gate: Gate) -> Self {
        Self {
            installed: INSTALLED.get(),
            _gate: gate,
        }
    }

    /// The installed sinks, which the diagnostics of `settings` read; `None` when another
    /// subscriber was installed first.
    pub(crate) const fn installed(&self) -> Option<&'static gatuno_logging::Logging> {
        self.installed
    }
}

#[uniffi::export]
impl Logging {
    /// The paths of the log files that exist, the rotated one first and the current one last,
    /// for the export (#425) and the init-error screen (#564).
    #[must_use]
    pub fn log_files(&self) -> Vec<String> {
        self.installed
            .map(gatuno_logging::Logging::log_files)
            .unwrap_or_default()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }
}
