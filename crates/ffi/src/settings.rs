//! `UniFFI` bindings of the `gatuno-settings` crate.
//!
//! Records, objects and error mapping go here and in no other file. The object of the settings
//! hub is #421; the diagnostics of the about page are at the end (#425).

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_core::ErrorCode;
use gatuno_settings::adapters::LoggerFiles;
use gatuno_settings::application::Diagnostics;

use crate::gate::Gate;
use crate::start::{Feature, Over};

/// The `settings` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Settings {
    _inner: gatuno_settings::Settings,
    diagnostics: Diagnostics,
    gate: Gate,
}

impl Feature for Settings {
    /// Over the logger.
    fn build(gate: Gate, over: &Over<'_>) -> Self {
        let logs = LoggerFiles::new(over.capabilities.logging.installed());
        Self {
            _inner: gatuno_settings::Settings::build(),
            diagnostics: Diagnostics::new(Arc::new(logs)),
            gate,
        }
    }
}

// The diagnostics of the about page (#425).

#[uniffi::export]
impl Settings {
    /// The diagnostics of the about page. It takes no input and reads nothing yet; the caller
    /// closes it when the page leaves the back stack. A guest can open it.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open_diagnostics(&self) -> Result<Arc<DiagnosticsScreen>, ErrorCode> {
        self.gate.enter()?;
        Ok(Arc::new(DiagnosticsScreen {
            diagnostics: self.diagnostics.clone(),
            gate: self.gate.clone(),
        }))
    }
}

/// The diagnostics object of the about page (`SET-C14`). It has one command and no state.
#[derive(Debug, uniffi::Object)]
pub struct DiagnosticsScreen {
    diagnostics: Diagnostics,
    gate: Gate,
}

#[uniffi::export]
impl DiagnosticsScreen {
    /// Flushes the log and answers the paths of its files, newest first: the current one, then
    /// the rotated ones. Empty when nothing was logged. It needs no server.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command, or `Transient` when it stops
    /// meanwhile.
    pub async fn log_files(&self) -> Result<LogFileList, ErrorCode> {
        let diagnostics = self.diagnostics.clone();
        self.gate.run_cancellable(listed(diagnostics)).await
    }
}

/// The log files of the app.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct LogFileList {
    /// The absolute path of each file, newest first.
    pub paths: Vec<String>,
}

/// Lists the files on a blocking thread, since the flush and the listing wait for the disk.
async fn listed(diagnostics: Diagnostics) -> Result<LogFileList, ErrorCode> {
    let files = tokio::task::spawn_blocking(move || diagnostics.log_files()).await;
    files
        .map(|paths| list_of(&paths))
        .map_err(|_| ErrorCode::Transient)
}

fn list_of(files: &[PathBuf]) -> LogFileList {
    let paths = files.iter().map(|path| path.to_string_lossy().into_owned());
    LogFileList {
        paths: paths.collect(),
    }
}
