//! Test constructors (#591): run code under the pipeline without a global subscriber.

use std::path::Path;
use std::sync::{Arc, Mutex};

use tracing::Level;

use crate::file_sink::FileSink;
use crate::{LineSink, LogLevel, sinks, subscriber};

/// Keeps every line it receives.
#[derive(Debug, Default)]
struct Memory {
    /// The lines, in order.
    lines: Arc<Mutex<Vec<String>>>,
}

impl LineSink for Memory {
    fn write(&self, _level: Level, line: &str) {
        self.lines
            .lock()
            .map(|mut lines| lines.push(line.to_owned()))
            .ok();
    }
}

/// Runs `run` with the pipeline installed for this thread only, writing files of at most
/// `max_file_bytes` into `dir`, and returns its result and the lines the memory sink got.
pub fn capture<T>(dir: &Path, max_file_bytes: u64, run: impl FnOnce() -> T) -> (T, Vec<String>) {
    let memory = Memory::default();
    let lines = Arc::clone(&memory.lines);
    let mut all = sinks(&Arc::new(FileSink::new(dir, max_file_bytes)));
    all.push(Box::new(memory));
    let result = tracing::subscriber::with_default(subscriber(LogLevel::Trace.into(), all), run);
    let captured = lines.lock().map(|held| held.clone()).unwrap_or_default();
    (result, captured)
}
