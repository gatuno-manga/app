//! The file port over the file system. A read runs on the blocking pool of the runtime.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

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
    let mut file = File::open(path).map_err(|_| FileUnreadable)?;
    let size = file.metadata().map_err(|_| FileUnreadable)?.len();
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
