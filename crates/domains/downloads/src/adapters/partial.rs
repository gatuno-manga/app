//! The temporary file of a chapter: `<root>/.partial/<chapter>.part`, and beside it, for a file that
//! a cut transfer may go on with, the note `<chapter>.json` of the version its bytes are of and how
//! many of them are safe on the disk.
//!
//! What a crash leaves is a prefix of that version or nothing (#897). The length of the file proves
//! nothing after a power cut: a file system may store it before the blocks, which then read as zeros
//! and look written. So only the bytes the note counts are used, and it counts them after they were
//! synced: every [`SYNC`] bytes, and when the transfer lets go of the file. A process that is killed
//! loses at most what came after the last note. The note is replaced whole, by a rename.
//!
//! A new file can be written beside the saved one (`<chapter>.next`), which stays until the new one
//! is longer: the note names its file, so the one rename puts the new bytes in the place of the old.
//!
//! A note that was deleted may come back with a power cut. Before a file it could be taken for
//! starts, its end is synced; a file that is not kept has a name no note can give
//! (`<chapter>.once`), so a small one needs no sync for that.

use std::fmt::Write as _;
use std::fs::File;
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use gatuno_core::ChapterId;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::runtime::{Handle, TryCurrentError};
use tokio::sync::OwnedMutexGuard;

use crate::adapters::disk::PARTIAL;
use crate::domain::{ByteCount, FileName, Saved, Source, Validator, Version};

/// The bytes kept before they reach the file: a page is a few hundred kilobytes, and the writes
/// of one are fewer for it.
const BUFFER: usize = 256 * 1024;

/// The bytes after which a file that is kept is synced and noted: 4 MiB. It costs three syncs, which
/// a phone does in some tens of milliseconds, so a fast download is hardly slower for them; and
/// what a killed process has to fetch again is half a minute at 1 Mbit/s.
const SYNC: u64 = 4 * 1024 * 1024;

/// Which of the files of a chapter: each has its own extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Slot {
    /// `.part`, the file of a transfer that may be gone on from.
    Part,
    /// `.next`, the same, for one written beside a [`Slot::Part`]; they take turns.
    Next,
    /// `.once`, a file that is never gone on from.
    Once,
}

impl Slot {
    const ALL: [Self; 3] = [Self::Part, Self::Next, Self::Once];

    const fn extension(self) -> &'static str {
        match self {
            Self::Part => "part",
            Self::Next => "next",
            Self::Once => "once",
        }
    }

    /// The one for a file written beside this one.
    const fn other(self) -> Self {
        match self {
            Self::Part => Self::Next,
            _ => Self::Part,
        }
    }
}

/// The extension of its note.
const NOTE: &str = "json";

/// The extension of a note that is being written.
const DRAFT: &str = "tmp";

/// The version a temporary file is of and how much of it is safe. The address is a hash: it may
/// be a signed one, and is only compared.
#[derive(Debug, Serialize, Deserialize)]
struct Note {
    name: String,
    address: String,
    validator: Named,
    total: u64,
    synced: u64,
    file: Slot,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Named {
    Etag(String),
    LastModified(String),
}

impl Note {
    /// The note of a file that is empty yet.
    fn of(version: &Version, file: Slot) -> Self {
        Self {
            name: version.name.as_str().to_owned(),
            address: hashed(&version.url),
            validator: match &version.validator {
                Validator::Tag(text) => Named::Etag(text.clone()),
                Validator::Date(text) => Named::LastModified(text.clone()),
            },
            total: version.total.get(),
            synced: 0,
            file,
        }
    }
}

impl Note {
    /// The version, when it is one of `source`.
    fn version_of(&self, source: &Source) -> Option<Version> {
        let version = Version {
            name: FileName::new(&self.name).ok()?,
            url: source.url.clone(),
            validator: match &self.validator {
                Named::Etag(text) => Validator::Tag(text.clone()),
                Named::LastModified(text) => Validator::Date(text.clone()),
            },
            total: ByteCount::new(self.total),
        };
        let same = self.address == hashed(&source.url) && version.is_of(source);
        same.then_some(version)
    }
}

fn hashed(url: &str) -> String {
    let digest = Sha256::digest(url.as_bytes());
    digest.iter().copied().fold(String::new(), with_byte)
}

/// Writing to a `String` does not fail.
fn with_byte(mut text: String, byte: u8) -> String {
    write!(text, "{byte:02x}").unwrap_or_default();
    text
}

/// Where the temporary file of a chapter is, with its note.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    directory: PathBuf,
    chapter: String,
    note: PathBuf,
    draft: PathBuf,
}

impl Spot {
    pub(super) fn of(root: &Path, chapter: &ChapterId) -> Self {
        let directory = root.join(PARTIAL);
        let named = |extension: &str| directory.join(format!("{chapter}.{extension}"));
        Self {
            chapter: chapter.as_str().to_owned(),
            note: named(NOTE),
            draft: named(DRAFT),
            directory,
        }
    }

    /// Deletes the file and its note. The note goes first, and once more after the file: a transfer
    /// that is being let go may write it in between.
    pub(super) fn clear(&self) {
        remove(&self.note);
        let files = Slot::ALL.map(|slot| self.bytes(slot));
        files.iter().map(PathBuf::as_path).for_each(remove);
        remove(&self.draft);
        remove(&self.note);
    }

    fn bytes(&self, slot: Slot) -> PathBuf {
        let name = format!("{}.{}", self.chapter, slot.extension());
        self.directory.join(name)
    }

    fn remove(&self, slot: Slot) {
        remove(&self.bytes(slot));
    }

    /// Whether `path` is the note or the file it names, with both there: anything else is what a crash
    /// left.
    fn has(&self, path: &Path) -> bool {
        let named = self.noted().map(|note| self.bytes(note.file));
        named.is_some_and(|bytes| bytes.is_file() && (*path == bytes || *path == self.note))
    }

    fn noted(&self) -> Option<Note> {
        serde_json::from_slice(&std::fs::read(&self.note).ok()?).ok()
    }

    /// Puts `note` in place of the last one: whole, and on the disk when it returns.
    fn write(&self, note: &Note) -> std::io::Result<()> {
        let mut draft = File::create(&self.draft)?;
        draft.write_all(&serde_json::to_vec(note)?)?;
        draft.sync_all()?;
        std::fs::rename(&self.draft, &self.note)?;
        synced(&self.directory)
    }

    /// An empty file in place of what is there, noted later when its bytes are worth keeping.
    pub(super) fn create(self, version: Option<&Version>) -> std::io::Result<Written> {
        self.clear();
        std::fs::create_dir_all(&self.directory)?;
        version.map_or(Ok(()), |_| synced(&self.directory))?;
        self.start(version, (Slot::Part, None))
    }

    /// An empty file in `slot`, beside a saved one of the length `rival` if there is one.
    fn start(
        self,
        version: Option<&Version>,
        (slot, rival): (Slot, Option<u64>),
    ) -> std::io::Result<Written> {
        let slot = version.map_or(Slot::Once, |_| slot);
        let path = self.bytes(slot);
        remove(&path);
        Ok(Written {
            file: File::create_new(&path)?,
            slot,
            spot: self,
            buffer: Vec::new(),
            length: 0,
            note: version.map(|version| Note::of(version, slot)),
            rival,
            fate: version.map_or(Fate::Deleted, |_| Fate::Kept),
        })
    }

    /// The bytes left of `source`, and the file to append to. Anything else that is there goes.
    pub(super) fn reopen(self, source: &Source) -> Option<(Saved, Written)> {
        let found = left(&self, source);
        let ((file, length), version, note) = kept_or_cleared(&self, found)?;
        let written = Written {
            file,
            spot: self,
            buffer: Vec::new(),
            length,
            slot: note.file,
            note: Some(note),
            rival: None,
            fate: Fate::Kept,
        };
        let length = ByteCount::new(length);
        Some((Saved { version, length }, written))
    }
}

/// Syncs the names in a directory.
fn synced(directory: &Path) -> std::io::Result<()> {
    File::open(directory)?.sync_all()
}

/// The file the note of `spot` is of, when that is a version of `source`.
fn left(spot: &Spot, source: &Source) -> Option<((File, u64), Version, Note)> {
    let note = spot.noted()?;
    let version = note.version_of(source)?;
    Some((opened(&spot.bytes(note.file), &note)?, version, note))
}

/// `found`, with what is there deleted when it is nothing.
fn kept_or_cleared<T>(spot: &Spot, found: Option<T>) -> Option<T> {
    if found.is_none() {
        spot.clear();
    }
    found
}

/// The file at `path`, cut to the bytes the note counts, and their number: more than none, and never
/// all of the total, since the rest that is asked for has to be something.
fn opened(path: &Path, note: &Note) -> Option<(File, u64)> {
    let mut file = File::options().write(true).open(path).ok()?;
    let there = file.metadata().ok()?.len() >= note.synced;
    let length = note.synced.min(note.total.saturating_sub(1));
    (there && length > 0).then_some(())?;
    file.set_len(length).ok()?;
    file.seek(SeekFrom::Start(length)).ok()?;
    Some((file, length))
}

/// What becomes of a temporary file that is let go before it has its final name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// Its bytes stay for the next transfer.
    Kept,
    /// It is deleted.
    Deleted,
    /// It has its final name.
    Finished,
}

/// A temporary file being written.
#[derive(Debug)]
pub(super) struct Written {
    file: File,
    slot: Slot,
    spot: Spot,
    buffer: Vec<u8>,
    /// How many bytes were written.
    length: u64,
    /// The note, as it was last written; none for a file that is not kept.
    note: Option<Note>,
    /// The length of the saved file this one is written beside, until it takes its place.
    rival: Option<u64>,
    fate: Fate,
}

impl Written {
    /// Takes bytes, and says whether enough wait for a write.
    pub(super) fn take(&mut self, bytes: &[u8]) -> bool {
        self.buffer.extend_from_slice(bytes);
        self.buffer.len() >= BUFFER
    }

    /// Writes the bytes that wait, and notes them when enough were written since the last time.
    pub(super) fn write_waiting(&mut self) -> std::io::Result<()> {
        self.put_waiting()?;
        let noted = self.noted().unwrap_or(self.length);
        let unsynced = self.length.saturating_sub(noted);
        match (unsynced, self.rival) {
            (0, _) | (0..SYNC, None) => Ok(()),
            (_, Some(saved)) if self.length <= saved => Ok(()),
            _ => self.keep(),
        }
    }

    /// A new file beside this one, which stays as it is saved until the new one is longer.
    pub(super) fn beside(mut self, version: Option<&Version>) -> std::io::Result<Self> {
        let rival = self.is_kept().then_some(self.length);
        let slot = self.slot.other();
        self.fate = Fate::Finished;
        self.spot.clone().start(version, (slot, rival))
    }

    /// Writes all that waits; a file with a failed write is not kept.
    fn put_waiting(&mut self) -> std::io::Result<()> {
        let bytes = std::mem::take(&mut self.buffer);
        let done = self.file.write_all(&bytes);
        let more = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        self.length = self.length.saturating_add(more);
        done.inspect_err(|_| self.spoil())
    }

    /// How many bytes the note counts; none for a file without one.
    fn noted(&self) -> Option<u64> {
        self.note.as_ref().map(|note| note.synced)
    }

    /// Syncs what was written, and then notes it, in the place of a file it was written beside. After a failure the bytes are not trusted: a second
    /// sync may say that all is well when it is not.
    fn keep(&mut self) -> std::io::Result<()> {
        let done = self.sync_and_note();
        done.inspect_err(|_| self.spoil())
    }

    fn sync_and_note(&mut self) -> std::io::Result<()> {
        self.file.sync_data()?;
        let note = self.note.take().map(|note| Note {
            synced: self.length,
            ..note
        });
        self.note = note;
        let written = self.note.as_ref().map(|note| self.spot.write(note));
        written.unwrap_or(Ok(()))?;
        let replaced = self.rival.take().map(|_| self.slot.other());
        let old = replaced.map(|slot| self.spot.bytes(slot));
        old.as_deref().into_iter().for_each(remove);
        Ok(())
    }

    /// The bytes are of no use: the file goes when it is let go.
    pub(super) const fn spoil(&mut self) {
        self.fate = Fate::Deleted;
    }

    /// Writes what waits and syncs, then gives the file its final name in `home` and reads its
    /// length.
    ///
    /// The sync comes before the rename and so before the record says anything of the file, small ones
    /// too: a whole length never stands for bytes that are not there. The rename is not synced: a
    /// power cut that undoes it leaves no file, which the check of the start finds (`DOWN-C21`). So a
    /// page costs one sync.
    ///
    /// The final name and the stored length are two steps, not one (#736): an abort of the
    /// task between the rename and the record, or a crash there, leaves a whole file with no
    /// stored length. It is harmless: the engine fetches the file again (a file counts as kept
    /// only with a stored length that matches the disk), and the reconcile sweeps a file no
    /// record claims. Recording the length first or adopting the file at reconcile would save
    /// that one refetch; it is not worth a second source of truth for it.
    pub(super) fn name(mut self, home: &Path, name: &FileName) -> std::io::Result<ByteCount> {
        self.spoil();
        self.put_waiting()?;
        self.file.sync_all()?;
        let target = home.join(name.as_str());
        std::fs::create_dir_all(target.parent().unwrap_or(home))?;
        std::fs::rename(self.spot.bytes(self.slot), &target)?;
        self.fate = Fate::Finished;
        self.finish_others();
        Ok(ByteCount::new(std::fs::metadata(&target)?.len()))
    }

    /// Deletes the note, and the file this one was written beside.
    fn finish_others(&self) {
        match self.rival {
            Some(_) => self.spot.clear(),
            None => remove(&self.spot.note),
        }
    }

    /// Deletes what is of no use: this file, and what else there is of the chapter but a saved file
    /// that is longer.
    fn delete(&self) {
        match self.rival {
            Some(_) => self.spot.remove(self.slot),
            None => self.spot.clear(),
        }
    }

    /// Whether the file stays, with all it has noted: the last write of a transfer that lets go of it.
    fn is_kept(&mut self) -> bool {
        let least = self.rival.unwrap_or(0);
        let written = self.put_waiting().is_ok() && self.length > least;
        let noted = self.noted() == Some(self.length);
        let kept = written && (noted || self.keep().is_ok());
        // Deleted meanwhile, with its chapter: a note alone is of nothing.
        kept && self.spot.bytes(self.slot).exists()
    }
}

impl Drop for Written {
    /// It writes and syncs, so it is for a thread that may block: [`Claimed`] sees to that.
    fn drop(&mut self) {
        let kept = self.fate == Fate::Kept && self.is_kept();
        let of_no_use = !kept && self.fate != Fate::Finished;
        of_no_use
            .then_some(&*self)
            .into_iter()
            .for_each(Self::delete);
    }
}

/// A [`Written`] and the claim on the temporary file of its chapter, which it gives back after the
/// last write. Letting go of it on any thread leaves that write to one that may block.
#[derive(Debug)]
pub(super) struct Claimed(Option<(Written, OwnedMutexGuard<()>)>);

impl Claimed {
    pub(super) const fn new(written: Written, claim: OwnedMutexGuard<()>) -> Self {
        Self(Some((written, claim)))
    }

    /// The file, for a thread that may block.
    pub(super) fn written(&mut self) -> std::io::Result<&mut Written> {
        let held = self.0.as_mut().map(|(written, _)| written);
        held.ok_or_else(|| ErrorKind::NotFound.into())
    }

    /// The file and the claim apart, for a thread that may block.
    pub(super) const fn take(&mut self) -> Option<(Written, OwnedMutexGuard<()>)> {
        self.0.take()
    }
}

impl Drop for Claimed {
    fn drop(&mut self) {
        // The file is dropped before the claim, in the order of the pair. A runtime that is shutting
        // down, or none, drops both here.
        let held = self.0.take();
        let handed = held.map(|held| (Handle::try_current(), held));
        handed.into_iter().for_each(let_go);
    }
}

fn let_go(
    (runtime, held): (
        Result<Handle, TryCurrentError>,
        (Written, OwnedMutexGuard<()>),
    ),
) {
    if let Ok(runtime) = runtime {
        drop(runtime.spawn_blocking(move || drop(held)));
    }
}

/// Deletes the temporary files of the chapters that are not in `unfinished`, and of those what is not
/// a note with the file it names.
pub(super) fn prune(root: &Path, unfinished: &[ChapterId]) {
    let entries = std::fs::read_dir(root.join(PARTIAL));
    let paths = entries
        .into_iter()
        .flatten()
        .flatten()
        .map(|each| each.path());
    paths
        .filter(|path| !is_kept(root, path, unfinished))
        .for_each(|path| remove(&path));
}

fn is_kept(root: &Path, path: &Path, unfinished: &[ChapterId]) -> bool {
    let stem = path.file_stem().and_then(|stem| stem.to_str());
    let chapter = stem.and_then(|stem| ChapterId::new(stem).ok());
    chapter
        .is_some_and(|chapter| unfinished.contains(&chapter) && Spot::of(root, &chapter).has(path))
}

fn remove(path: &Path) {
    let removed = std::fs::remove_file(path);
    let failed = removed.err();
    let failed = failed.filter(|cause| cause.kind() != ErrorKind::NotFound);
    failed.iter().for_each(note_failure);
}

fn note_failure(cause: &std::io::Error) {
    tracing::warn!(%cause, "a temporary file was not removed");
}
