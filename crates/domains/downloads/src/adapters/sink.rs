//! Writing the files: a temporary name first, the final name only when the file is whole.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::ChapterId;
use rustix::fs::statvfs;
use tokio::sync::{Mutex as Turn, OwnedMutexGuard};

use crate::adapters::partial::{Claimed, Spot};
use crate::domain::{
    ByteCount, FileName, Partial, PortFuture, Resumed, Saved, Sink, Source, Version, WriteFailure,
};

/// ENOSPC, for the platforms whose `ErrorKind` does not say it.
const NO_SPACE: i32 = 28;

/// Whose turn it is with the temporary file of each chapter.
type Turns = Mutex<HashMap<ChapterId, Arc<Turn<()>>>>;

/// The download directory as a place to write: `<root>/.partial/<chapter>.part` while a file
/// is written, `<root>/<chapter>/<final name>` once it is whole. A process has one, whose clones
/// share the turns.
#[derive(Debug, Clone)]
pub struct DiskSink {
    root: PathBuf,
    turns: Arc<Turns>,
}

impl DiskSink {
    /// The sink over the download directory `root`.
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            turns: Arc::default(),
        }
    }

    /// The claim on the temporary file of `chapter`, once the transfer that has it is done.
    async fn claim(&self, chapter: &ChapterId) -> OwnedMutexGuard<()> {
        self.turn(chapter).lock_owned().await
    }

    fn turn(&self, chapter: &ChapterId) -> Arc<Turn<()>> {
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        // One nobody holds or waits for has no other owner.
        turns.retain(|_, turn| Arc::strong_count(turn) > 1);
        Arc::clone(turns.entry(chapter.clone()).or_default())
    }

    /// The turns somebody may have.
    fn held(&self) -> Vec<Arc<Turn<()>>> {
        let turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        turns.values().map(Arc::clone).collect()
    }

    fn holding(&self, chapter: &ChapterId, claimed: Claimed) -> Box<dyn Partial> {
        Box::new(Temporary {
            home: self.root.join(chapter.as_str()),
            claimed: Some(claimed),
        })
    }

    async fn open(
        &self,
        chapter: &ChapterId,
        version: Option<Version>,
    ) -> Result<Box<dyn Partial>, WriteFailure> {
        let claim = self.claim(chapter).await;
        let spot = Spot::of(&self.root, chapter);
        // The file and the value that deletes it are made in one step. A transfer that is stopped
        // here drops the answer, and the file goes with it, also when it is made after the stop.
        let made = blocking(move || created(spot, version.as_ref(), claim)).await?;
        Ok(self.holding(chapter, made))
    }

    async fn reopen(&self, chapter: &ChapterId, source: Source) -> Option<Resumed> {
        let claim = self.claim(chapter).await;
        let spot = Spot::of(&self.root, chapter);
        let work = move || Ok(reopened(&spot, &source, claim));
        let (saved, claimed) = blocking(work).await.ok().flatten()?;
        Some(Resumed {
            saved,
            partial: self.holding(chapter, claimed),
        })
    }
}

/// Waits for each turn once.
async fn all_free(turns: Vec<Arc<Turn<()>>>) {
    for turn in turns {
        drop(turn.lock().await);
    }
}

fn created(
    spot: Spot,
    version: Option<&Version>,
    claim: OwnedMutexGuard<()>,
) -> std::io::Result<Claimed> {
    Ok(Claimed::new(spot.create(version)?, claim))
}

/// Writes what waits, and gives the file back.
fn flushed(mut claimed: Claimed) -> std::io::Result<Claimed> {
    claimed.written()?.write_waiting()?;
    Ok(claimed)
}

fn reopened(spot: &Spot, source: &Source, claim: OwnedMutexGuard<()>) -> Option<(Saved, Claimed)> {
    let (saved, written) = spot.clone().reopen(source)?;
    Some((saved, Claimed::new(written, claim)))
}

/// Runs `work` on a thread that may block. It goes on when the caller is stopped, and what it answers
/// is dropped there.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::io::Result<T> + Send + 'static,
) -> Result<T, WriteFailure> {
    let done = tokio::task::spawn_blocking(work).await;
    let done = done.map_err(|_| WriteFailure::Other)?;
    done.map_err(|cause| failure(&cause))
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
    fn saved<'port>(
        &'port self,
        chapter: &'port ChapterId,
        source: &'port Source,
    ) -> PortFuture<'port, Option<Resumed>> {
        Box::pin(self.reopen(chapter, source.clone()))
    }

    fn create<'port>(
        &'port self,
        chapter: &'port ChapterId,
        version: Option<&'port Version>,
    ) -> PortFuture<'port, Result<Box<dyn Partial>, WriteFailure>> {
        Box::pin(self.open(chapter, version.cloned()))
    }

    fn settled(&self) -> PortFuture<'_, ()> {
        Box::pin(all_free(self.held()))
    }

    fn free(&self) -> Option<ByteCount> {
        let existing = self.root.ancestors().find(|path| path.exists())?;
        let found = statvfs(existing).ok()?;
        Some(ByteCount::new(
            found.f_bavail.saturating_mul(found.f_frsize),
        ))
    }
}

/// A file being written. Dropping it, as a transfer that is stopped does, deletes it or keeps its
/// bytes, as it was made.
#[derive(Debug)]
struct Temporary {
    home: PathBuf,
    /// None while a write has it, and after one that failed.
    claimed: Option<Claimed>,
}

impl Temporary {
    async fn append(&mut self, bytes: &[u8]) -> Result<(), WriteFailure> {
        let due = self
            .claimed
            .as_mut()
            .map(|claimed| claimed.written().is_ok_and(|written| written.take(bytes)));
        match due {
            Some(false) => Ok(()),
            Some(true) => self.flush().await,
            None => Err(WriteFailure::Other),
        }
    }

    /// Hands the file to the write and takes it back, so that a stop leaves it with the write.
    async fn flush(&mut self) -> Result<(), WriteFailure> {
        let claimed = self.claimed.take().ok_or(WriteFailure::Other)?;
        let work = move || flushed(claimed);
        self.claimed = Some(blocking(work).await?);
        Ok(())
    }

    async fn commit(self, name: FileName) -> Result<ByteCount, WriteFailure> {
        let Self { home, claimed } = self;
        let mut claimed = claimed.ok_or(WriteFailure::Other)?;
        let (written, claim) = claimed.take().ok_or(WriteFailure::Other)?;
        // The claim comes back with the answer, after the last write.
        let named = blocking(move || Ok((written.name(&home, &name)?, claim))).await;
        named.map(|(length, _claim)| length)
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
        Box::pin((*self).commit(name.clone()))
    }

    fn beside(
        mut self: Box<Self>,
        version: Option<&Version>,
    ) -> PortFuture<'_, Result<Box<dyn Partial>, WriteFailure>> {
        let (home, claimed) = (self.home.clone(), self.claimed.take());
        Box::pin(another(home, claimed, version.cloned()))
    }

    fn discard(mut self: Box<Self>) -> PortFuture<'static, ()> {
        let claimed = self.claimed.take();
        Box::pin(thrown_away(claimed))
    }
}

async fn another(
    home: PathBuf,
    claimed: Option<Claimed>,
    version: Option<Version>,
) -> Result<Box<dyn Partial>, WriteFailure> {
    let mut claimed = claimed.ok_or(WriteFailure::Other)?;
    let made = blocking(move || {
        let (written, claim) = claimed.take().ok_or(ErrorKind::NotFound)?;
        Ok(Claimed::new(written.beside(version.as_ref())?, claim))
    });
    let claimed = Some(made.await?);
    Ok(Box::new(Temporary { home, claimed }))
}

/// Deletes the file, and returns when it is gone.
async fn thrown_away(claimed: Option<Claimed>) {
    let work = move || {
        spoiled(claimed);
        Ok(())
    };
    blocking(work).await.unwrap_or_default();
}

fn spoiled(claimed: Option<Claimed>) {
    // The pair is dropped as one: the file goes before the claim is given back.
    let mut held = claimed.and_then(|mut claimed| claimed.take());
    if let Some((written, _)) = held.as_mut() {
        written.spoil();
    }
}
