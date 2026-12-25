//! The temporary file of a chapter: `<root>/.partial/<chapter>.part`, and beside it, for a file that
//! a cut transfer may go on with, the note `<chapter>.json` of the version its bytes are of and how
//! many of them are safe on the disk.
//!
//! What a crash leaves is a prefix of that version or nothing (#897). The length of the file proves
//! nothing after a power cut: a file system may store it before the blocks, which then read as zeros
//! and look written. So only the bytes the note counts are used, and it counts them after they were
//! synced: every [`SYNC`] bytes, and when the transfer lets go of the file. A process that is killed
//! loses at most what came after the last note. The note is replaced whole, by a rename. Before the
//! file of another version starts, the note of the last one is gone from the disk too, so that it
//! cannot come back over the bytes of others.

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

/// The extension of the temporary file.
const BYTES: &str = "part";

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
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Named {
    Etag(String),
    LastModified(String),
}

impl From<&Version> for Note {
    fn from(version: &Version) -> Self {
        Self {
            name: version.name.as_str().to_owned(),
            address: hashed(&version.url),
            validator: match &version.validator {
                Validator::Tag(text) => Named::Etag(text.clone()),
                Validator::Date(text) => Named::LastModified(text.clone()),
            },
            total: version.total.get(),
            synced: 0,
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
    bytes: PathBuf,
    note: PathBuf,
    draft: PathBuf,
}

impl Spot {
    pub(super) fn of(root: &Path, chapter: &ChapterId) -> Self {
        let directory = root.join(PARTIAL);
        let named = |extension: &str| directory.join(format!("{chapter}.{extension}"));
        Self {
            bytes: named(BYTES),
            note: named(NOTE),
            draft: named(DRAFT),
            directory,
        }
    }

    /// Deletes the file and its note. The note goes first, and once more after the file: a transfer
    /// that is being let go may write it in between.
    pub(super) fn clear(&self) {
        self.forget();
        let _gone = [&self.bytes, &self.draft].map(remove);
        self.forget();
    }

    /// Deletes the note, on the disk too.
    fn forget(&self) {
        let gone = remove(&self.note).then(|| synced(&self.directory));
        gone.and_then(Result::err).iter().for_each(note_failure);
    }

    /// Whether it has both a file and a note: one with none is what a crash left.
    fn is_pair(&self) -> bool {
        self.bytes.is_file() && self.note.is_file()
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
        Ok(Written {
            file: File::create_new(&self.bytes)?,
            spot: self,
            buffer: Vec::new(),
            length: 0,
            note: version.map(Note::from),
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
            note: Some(note),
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
    Some((opened(&spot.bytes, &note)?, version, note))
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
    spot: Spot,
    buffer: Vec<u8>,
    /// How many bytes were written.
    length: u64,
    /// The note, as it was last written; none for a file that is not kept.
    note: Option<Note>,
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
        match self.length.saturating_sub(noted) {
            0..SYNC => Ok(()),
            _ => self.keep(),
        }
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

    /// Syncs what was written, and then notes it. After a failure the bytes are not trusted: a second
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
        written.unwrap_or(Ok(()))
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
        std::fs::rename(&self.spot.bytes, &target)?;
        self.fate = Fate::Finished;
        self.spot.forget();
        Ok(ByteCount::new(std::fs::metadata(&target)?.len()))
    }

    /// Whether the file stays, with all it has noted: the last write of a transfer that lets go of it.
    fn is_kept(&mut self) -> bool {
        let written = self.put_waiting().is_ok() && self.length > 0;
        let noted = self.noted() == Some(self.length);
        let kept = written && (noted || self.keep().is_ok());
        // Deleted meanwhile, with its chapter: a note alone is of nothing.
        kept && self.spot.bytes.exists()
    }
}

impl Drop for Written {
    /// It writes and syncs, so it is for a thread that may block: [`Claimed`] sees to that.
    fn drop(&mut self) {
        let kept = self.fate == Fate::Kept && self.is_kept();
        let of_no_use = !kept && self.fate != Fate::Finished;
        of_no_use
            .then_some(&self.spot)
            .into_iter()
            .for_each(Spot::clear);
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
/// a file with its note.
pub(super) fn prune(root: &Path, unfinished: &[ChapterId]) {
    let directory = root.join(PARTIAL);
    let entries = std::fs::read_dir(&directory);
    let paths = entries
        .into_iter()
        .flatten()
        .flatten()
        .map(|each| each.path());
    let gone = paths
        .filter(|path| !is_kept(root, path, unfinished))
        .filter(remove)
        .count();
    let done = (gone > 0).then(|| synced(&directory));
    done.and_then(Result::err).iter().for_each(note_failure);
}

fn is_kept(root: &Path, path: &Path, unfinished: &[ChapterId]) -> bool {
    let stem = path.file_stem().and_then(|stem| stem.to_str());
    let chapter = stem.and_then(|stem| ChapterId::new(stem).ok());
    chapter.is_some_and(|chapter| {
        let spot = Spot::of(root, &chapter);
        let own = *path == spot.bytes || *path == spot.note;
        own && unfinished.contains(&chapter) && spot.is_pair()
    })
}

/// Deletes a file, and says whether there was one.
fn remove(path: &PathBuf) -> bool {
    let removed = std::fs::remove_file(path);
    let failed = removed.as_ref().err();
    let failed = failed.filter(|cause| cause.kind() != ErrorKind::NotFound);
    failed.into_iter().for_each(note_failure);
    removed.is_ok()
}

fn note_failure(cause: &std::io::Error) {
    tracing::warn!(%cause, "a temporary file was not removed");
}
