//! The file port over the file system. A read runs on the blocking pool of the runtime.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use rustix::fs::{Mode, OFlags};
use rustix::io::retry_on_intr;

use crate::domain::{FileRead, FileUnreadable, HEAD_BYTES, ImageFiles, PortFuture};

/// The files of the device, read by path.
#[derive(Debug, Clone, Copy, Default)]
pub struct DiskImages;

impl ImageFiles for DiskImages {
    fn read<'port>(
        &'port self,
        path: &'port Path,
        limit: u64,
    ) -> PortFuture<'port, Result<FileRead, FileUnreadable>> {
        Box::pin(read_on_pool(path.to_path_buf(), limit))
    }
}

async fn read_on_pool(path: PathBuf, limit: u64) -> Result<FileRead, FileUnreadable> {
    let reading = tokio::task::spawn_blocking(move || read_within(&path, limit));
    reading.await.map_err(|_| FileUnreadable)?
}

/// The whole file when it is within `limit`, its first bytes when it is over.
fn read_within(path: &Path, limit: u64) -> Result<FileRead, FileUnreadable> {
    let (mut file, size) = open_regular(path)?;
    if size > limit {
        return read_up_to(&mut file, head_len()).map(FileRead::Over);
    }
    // One byte past the limit shows a file that grew since its size was read.
    let bytes = read_up_to(&mut file, limit.saturating_add(1))?;
    Ok(if is_over(bytes.len(), limit) {
        FileRead::Over(head_of(bytes))
    } else {
        FileRead::Whole(bytes)
    })
}

/// Opens a regular file, and answers it with its size. The type is the one of the file that was
/// opened, not of whatever the path names by then. `NONBLOCK` is for the open itself, which would
/// wait for the writer of a FIFO; it changes nothing for a regular file.
fn open_regular(path: &Path) -> Result<(File, u64), FileUnreadable> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC;
    let opened = retry_on_intr(|| rustix::fs::open(path, flags, Mode::empty()));
    let file = File::from(opened.map_err(|_| FileUnreadable)?);
    let found = file.metadata().map_err(|_| FileUnreadable)?;
    found
        .is_file()
        .then_some((file, found.len()))
        .ok_or(FileUnreadable)
}

fn read_up_to(file: &mut File, most: u64) -> Result<Vec<u8>, FileUnreadable> {
    let mut bytes = Vec::new();
    file.take(most)
        .read_to_end(&mut bytes)
        .map_err(|_| FileUnreadable)?;
    Ok(bytes)
}

fn head_len() -> u64 {
    u64::try_from(HEAD_BYTES).unwrap_or(u64::MAX)
}

fn is_over(length: usize, limit: u64) -> bool {
    u64::try_from(length).map_or(true, |length| length > limit)
}

fn head_of(mut bytes: Vec<u8>) -> Vec<u8> {
    bytes.truncate(HEAD_BYTES);
    bytes
}
