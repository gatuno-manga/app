//! Writing the files: a temporary name first, the final name only when the file is whole.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gatuno_core::ChapterId;
use rustix::fs::statvfs;
use tokio::fs::File;
use tokio::io::{AsyncWriteExt, BufWriter};

use crate::adapters::disk::PARTIAL;
use crate::domain::{ByteCount, FileName, Partial, PortFuture, Sink, WriteFailure};

/// The bytes kept before they reach the file: a page is a few hundred kilobytes, and the writes
/// of one are fewer for it.
const BUFFER: usize = 256 * 1024;

/// ENOSPC, for the platforms whose `ErrorKind` does not say it.
const NO_SPACE: i32 = 28;

/// The download directory as a place to write: `<root>/.partial/<chapter>-<n>.part` while a file
/// is written, `<root>/<chapter>/<final name>` once it is whole.
#[derive(Debug, Clone)]
pub struct DiskSink {
    root: PathBuf,
    sequence: Arc<AtomicU64>,
}

impl DiskSink {
    /// The sink over the download directory `root`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            sequence: Arc::new(AtomicU64::new(0)),
        }
    }

    async fn open(&self, chapter: &ChapterId) -> Result<Box<dyn Partial>, WriteFailure> {
        let directory = self.root.join(PARTIAL);
        tokio::fs::create_dir_all(&directory)
            .await
            .map_err(|cause| failure(&cause))?;
        let number = self.sequence.fetch_add(1, Ordering::Relaxed);
        let path = directory.join(format!("{chapter}-{number}.part"));
        let home = self.root.join(chapter.as_str());
        // The file and the value that deletes it are made in one step. A transfer that is stopped
        // here drops the answer, and the file goes with it, also when it is made after the stop.
        let made = tokio::task::spawn_blocking(move || Temporary::create(path, home)).await;
        let temporary = made.map_err(|_| WriteFailure::Other)?;
        Ok(Box::new(temporary.map_err(|cause| failure(&cause))?))
    }
}

fn failure(cause: &std::io::Error) -> WriteFailure {
    if is_full(cause) {
        WriteFailure::Full
    } else {
        other(cause)
    }
}

fn is_full(cause: &std::io::Error) -> bool {
    cause.kind() == ErrorKind::StorageFull || cause.raw_os_error() == Some(NO_SPACE)
}

fn other(cause: &std::io::Error) -> WriteFailure {
    tracing::warn!(%cause, "a download file could not be written");
    WriteFailure::Other
}

impl Sink for DiskSink {
    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter))
    }

    fn free(&self) -> Option<ByteCount> {
        let existing = self.root.ancestors().find(|path| path.exists())?;
        let found = statvfs(existing).ok()?;
        Some(ByteCount::new(
            found.f_bavail.saturating_mul(found.f_frsize),
        ))
    }
}

/// A file being written. Dropping it, as a transfer that is stopped does, deletes it.
#[derive(Debug)]
struct Temporary {
    path: PathBuf,
    home: PathBuf,
    file: BufWriter<File>,
}

impl Temporary {
    fn create(path: PathBuf, home: PathBuf) -> std::io::Result<Self> {
        let file = File::from_std(std::fs::File::create(&path)?);
        Ok(Self {
            path,
            home,
            file: BufWriter::with_capacity(BUFFER, file),
        })
    }

    async fn append(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        self.file
            .write_all(bytes)
            .await
            .map_err(|cause| failure(&cause))
    }

    /// Syncs, then gives the file its final name and reads its length.
    ///
    /// The final name and the stored length are two steps, not one (#736): an abort of the
    /// task between the rename and the record, or a crash there, leaves a whole file with no
    /// stored length. It is harmless: the engine fetches the file again (a file counts as kept
    /// only with a stored length that matches the disk), and the reconcile sweeps a file no
    /// record claims. Recording the length first or adopting the file at reconcile would save
    /// that one refetch; it is not worth a second source of truth for it.
    async fn commit(mut self, name: &FileName) -> Result<ByteCount, WriteFailure> {
        self.file.flush().await.map_err(|cause| failure(&cause))?;
        self.file
            .get_ref()
            .sync_all()
            .await
            .map_err(|cause| failure(&cause))?;
        let target = self.home.join(name.as_str());
        let directory = target.parent().unwrap_or(&self.home);
        tokio::fs::create_dir_all(directory)
            .await
            .map_err(|cause| failure(&cause))?;
        tokio::fs::rename(&self.path, &target)
            .await
            .map_err(|cause| failure(&cause))?;
        let length = tokio::fs::metadata(&target)
            .await
            .map_err(|cause| failure(&cause))?
            .len();
        Ok(ByteCount::new(length))
    }
}

impl Partial for Temporary {
    fn write<'port>(
        &'port mut self,
        bytes: &'port [u8],
    ) -> PortFuture<'port, Result<(), WriteFailure>> {
        Box::pin(self.append(bytes))
    }

    fn finish(self: Box<Self>, name: &FileName) -> PortFuture<'_, Result<ByteCount, WriteFailure>> {
        Box::pin((*self).commit(name))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        // After a rename there is nothing at the path; a file that is there is a partial one.
        std::fs::remove_file(&self.path).unwrap_or(());
    }
}
