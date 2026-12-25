//! The file sink: one current file and one rotated file, each capped, written over `std::fs`.

use std::fs::{File, OpenOptions, create_dir_all, metadata, rename};
use std::io::{Error, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::Level;

use crate::LineSink;

/// Files kept: the current one and one rotated.
pub const MAX_FILES: usize = 2;
/// The cap of each file, as in v0.4.1.
pub const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// Name of the current file.
const CURRENT_NAME: &str = "gatuno.log";
/// Name of the rotated file.
const ROTATED_NAME: &str = "gatuno.log.1";

/// The open file and the bytes it holds.
#[derive(Debug)]
struct Open {
    /// The file, in append mode.
    file: File,
    /// Its size in bytes.
    size: u64,
}

/// Writes lines to `<dir>/gatuno.log` and rotates to `<dir>/gatuno.log.1`.
#[derive(Debug)]
pub struct FileSink {
    /// The log directory.
    dir: PathBuf,
    /// The cap of one file.
    max_bytes: u64,
    /// The open file, or `None` until the first write and after a failure.
    open: Mutex<Option<Open>>,
}

impl FileSink {
    /// Creates the directory when it is missing and returns the sink. A failure here is
    /// not an error: the next write tries again.
    #[must_use]
    pub fn new(dir: &Path, max_bytes: u64) -> Self {
        drop(create_dir_all(dir));
        Self {
            dir: dir.to_path_buf(),
            max_bytes,
            open: Mutex::new(None),
        }
    }

    /// The files that exist, oldest first.
    #[must_use]
    pub fn files(dir: &Path) -> Vec<PathBuf> {
        [ROTATED_NAME, CURRENT_NAME]
            .iter()
            .map(|name| dir.join(name))
            .filter(|path| path.is_file())
            .collect()
    }

    /// Flushes the current file and returns the files that hold a line, the current one first.
    /// It waits for a line that is being written, and with it for its rotation, so a file is
    /// never listed while it changes its name.
    #[must_use]
    pub fn flushed_files(&self) -> Vec<PathBuf> {
        let mut guard = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        // A file that cannot be flushed is listed with the lines it has.
        drop(guard.as_mut().map(|open| open.file.flush()));
        let mut files = Self::files(&self.dir);
        drop(guard);
        files.retain(|path| holds_a_line(path));
        files.reverse();
        files
    }
}

/// Whether the file is there and not empty.
fn holds_a_line(path: &Path) -> bool {
    metadata(path).is_ok_and(|found| found.len() > 0)
}

impl LineSink for Arc<FileSink> {
    fn write(&self, level: Level, line: &str) {
        self.as_ref().write(level, line);
    }
}

impl LineSink for FileSink {
    fn write(&self, level: Level, line: &str) {
        let stamped = format!("{} {level} {line}", timestamp());
        // A failed write is dropped: logging never fails the caller, and the other sink
        // still holds the line. The file is closed on failure, so the next write reopens it.
        drop(append(self, &stamped));
    }
}

/// Locks the open file.
fn lock(sink: &FileSink) -> Result<MutexGuard<'_, Option<Open>>> {
    sink.open
        .lock()
        .map_err(|_| Error::other("the file sink lock is poisoned"))
}

/// Appends one line, rotating first when it would pass the cap.
#[expect(
    clippy::significant_drop_tightening,
    reason = "the lock serialises the rotation and the write of concurrent lines"
)]
fn append(sink: &FileSink, line: &str) -> Result<()> {
    let bytes = encode(line, sink.max_bytes);
    let length = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    let mut guard = lock(sink)?;
    // A handle to a file that was removed (a wipe, a deleted directory) would write into
    // nothing, so it is only kept while the file is still there.
    let held = guard
        .take()
        .filter(|_| sink.dir.join(CURRENT_NAME).exists());
    let open = held.map_or_else(|| open_current(sink), Ok)?;
    let mut open = rotate_if_full(sink, open, length)?;
    open.file.write_all(&bytes)?;
    open.size = open.size.saturating_add(length);
    *guard = Some(open);
    Ok(())
}

/// The line with a newline, cut to the cap on a character boundary.
fn encode(line: &str, max_bytes: u64) -> Vec<u8> {
    let room = usize::try_from(max_bytes.saturating_sub(1)).unwrap_or(usize::MAX);
    let end = line
        .char_indices()
        .map(|(start, character)| start.saturating_add(character.len_utf8()))
        .take_while(|end| *end <= room)
        .last()
        .unwrap_or(0);
    let mut bytes = line.get(..end).unwrap_or_default().as_bytes().to_vec();
    bytes.push(b'\n');
    bytes
}

/// Opens the current file for appending, creating the directory when it is missing.
fn open_current(sink: &FileSink) -> Result<Open> {
    create_dir_all(&sink.dir)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(sink.dir.join(CURRENT_NAME))?;
    let size = file.metadata()?.len();
    Ok(Open { file, size })
}

/// Moves the current file over the rotated one and starts a new current file, when a write of
/// `length` bytes would pass the cap.
fn rotate_if_full(sink: &FileSink, open: Open, length: u64) -> Result<Open> {
    if open.size == 0 || open.size.saturating_add(length) <= sink.max_bytes {
        return Ok(open);
    }
    drop(open);
    rename(sink.dir.join(CURRENT_NAME), sink.dir.join(ROTATED_NAME))?;
    open_current(sink)
}

/// Seconds and milliseconds since the Unix epoch, which sort and need no time crate.
fn timestamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    format!("{}.{:03}", elapsed.as_secs(), elapsed.subsec_millis())
}
