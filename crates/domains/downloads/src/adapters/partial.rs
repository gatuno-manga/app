//! The temporary file of a chapter: `<root>/.partial/<chapter>.part`, and beside it, for a file that
//! a cut transfer may go on with, the note `<chapter>.json` of the version its bytes are of.
//!
//! What a crash leaves is a prefix of that version or nothing (#897). The note is written for a file
//! that is new and empty, and never changed; a file for another version is another file, with the
//! note of the last one deleted first. The bytes go to the file in whole [`BLOCK`]s, each written
//! once, and the length of the file says how many there are. A power cut can leave a length that
//! runs ahead of the blocks, which then read as zeros: they are holes of the file, so the
//! bytes end at the first one.

use std::fs::File;
use std::io::{ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use gatuno_core::ChapterId;
use rustix::fs::{SeekFrom as Find, seek};
use serde::{Deserialize, Serialize};
use tokio::sync::OwnedMutexGuard;

use crate::adapters::disk::PARTIAL;
use crate::domain::{ByteCount, FileName, Saved, Source, Validator, Version};

/// What is written at once: whole pages of memory and blocks of the disk, whatever their size.
const BLOCK: usize = 64 * 1024;

/// [`BLOCK`] as a length on the disk.
const STEP: u64 = 64 * 1024;

/// The bytes kept before they reach the file: a page is a few hundred kilobytes, and the writes
/// of one are fewer for it.
const BUFFER: usize = 4 * BLOCK;

/// The extension of the temporary file.
const BYTES: &str = "part";

/// The extension of its note.
const NOTE: &str = "json";

/// The version a temporary file is of, as its note has it.
#[derive(Debug, Serialize, Deserialize)]
struct Note {
    name: String,
    url: String,
    validator: Named,
    total: u64,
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
            url: version.url.clone(),
            validator: match &version.validator {
                Validator::Tag(text) => Named::Etag(text.clone()),
                Validator::Date(text) => Named::LastModified(text.clone()),
            },
            total: version.total.get(),
        }
    }
}

impl Note {
    fn version(self) -> Option<Version> {
        Some(Version {
            name: FileName::new(&self.name).ok()?,
            url: self.url,
            validator: match self.validator {
                Named::Etag(text) => Validator::Tag(text),
                Named::LastModified(text) => Validator::Date(text),
            },
            total: ByteCount::new(self.total),
        })
    }
}

/// Where the temporary file of a chapter is, with its note.
#[derive(Debug, Clone)]
pub(super) struct Spot {
    bytes: PathBuf,
    note: PathBuf,
}

impl Spot {
    pub(super) fn of(root: &Path, chapter: &ChapterId) -> Self {
        let directory = root.join(PARTIAL);
        Self {
            bytes: directory.join(format!("{chapter}.{BYTES}")),
            note: directory.join(format!("{chapter}.{NOTE}")),
        }
    }

    /// Deletes the file and its note; the note first, so that no bytes are ever left under the note
    /// of others.
    pub(super) fn clear(&self) {
        [&self.note, &self.bytes].into_iter().for_each(remove);
    }

    /// Whether it has both a file and a note: one with none is what a crash left.
    fn is_pair(&self) -> bool {
        self.bytes.is_file() && self.note.is_file()
    }

    fn noted(&self) -> Option<Version> {
        let text = std::fs::read(&self.note).ok()?;
        serde_json::from_slice::<Note>(&text).ok()?.version()
    }

    /// An empty file in place of what is there, noted when its bytes are worth keeping.
    pub(super) fn create(self, version: Option<&Version>) -> std::io::Result<Written> {
        self.clear();
        self.bytes
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)?;
        let file = File::create_new(&self.bytes)?;
        // With no note the file is still good for this transfer.
        let noted = version.and_then(|version| self.write_note(version).ok());
        let noted = noted.map_or(Fate::Deleted, |()| Fate::Kept);
        Ok(Written {
            file,
            spot: self,
            buffer: Vec::new(),
            fate: noted,
        })
    }

    fn write_note(&self, version: &Version) -> std::io::Result<()> {
        let text = serde_json::to_vec(&Note::from(version))?;
        std::fs::write(&self.note, text)
    }

    /// The bytes left of `source`, and the file to append to. Anything else that is there goes.
    pub(super) fn reopen(self, source: &Source) -> Option<(Saved, Written)> {
        let found = self
            .noted()
            .filter(|version| version.is_of(source))
            .and_then(|version| Some((opened(&self.bytes, version.total)?, version)));
        let ((file, length), version) = kept_or_cleared(&self, found)?;
        let written = Written {
            file,
            spot: self,
            buffer: Vec::new(),
            fate: Fate::Kept,
        };
        Some((Saved { version, length }, written))
    }
}

/// `found`, with what is there deleted when it is nothing.
fn kept_or_cleared<T>(spot: &Spot, found: Option<T>) -> Option<T> {
    if found.is_none() {
        spot.clear();
    }
    found
}

/// The file at `path`, cut to the bytes that can be trusted, and their count.
fn opened(path: &Path, total: ByteCount) -> Option<(File, ByteCount)> {
    let mut file = File::options().read(true).write(true).open(path).ok()?;
    let length = usable(&file, total).filter(|length| *length > 0)?;
    file.set_len(length).ok()?;
    file.seek(SeekFrom::Start(length)).ok()?;
    Some((file, ByteCount::new(length)))
}

/// How many bytes of the file were written: whole blocks up to the first hole, and never all of the
/// total, since the rest that is asked for has to be something.
fn usable(file: &File, total: ByteCount) -> Option<u64> {
    let length = file.metadata().ok()?.len();
    // A file system that cannot tell its holes says nothing against the length.
    let hole = seek(file, Find::Hole(0)).unwrap_or(length);
    let end = length.min(hole).min(total.get().saturating_sub(1));
    end.checked_rem(STEP).map(|over| end.saturating_sub(over))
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
    fate: Fate,
}

impl Written {
    /// Takes bytes, and says whether enough wait for a write.
    pub(super) fn take(&mut self, bytes: &[u8]) -> bool {
        self.buffer.extend_from_slice(bytes);
        self.buffer.len() >= BUFFER
    }

    /// Writes the whole blocks that wait.
    pub(super) fn write_blocks(&mut self) -> std::io::Result<()> {
        let over = self.buffer.len().checked_rem(BLOCK).unwrap_or(0);
        let rest = self
            .buffer
            .split_off(self.buffer.len().saturating_sub(over));
        let blocks = std::mem::replace(&mut self.buffer, rest);
        self.put(&blocks)
    }

    /// Writes all of `bytes`; a file with a failed write is not kept.
    fn put(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let done = self.file.write_all(bytes);
        done.inspect_err(|_| self.spoil())
    }

    /// The bytes are of no use: the file goes when it is let go.
    pub(super) const fn spoil(&mut self) {
        self.fate = Fate::Deleted;
    }

    /// Writes what waits and syncs, then gives the file its final name in `home` and reads its
    /// length.
    ///
    /// The final name and the stored length are two steps, not one (#736): an abort of the
    /// task between the rename and the record, or a crash there, leaves a whole file with no
    /// stored length. It is harmless: the engine fetches the file again (a file counts as kept
    /// only with a stored length that matches the disk), and the reconcile sweeps a file no
    /// record claims. Recording the length first or adopting the file at reconcile would save
    /// that one refetch; it is not worth a second source of truth for it.
    pub(super) fn name(mut self, home: &Path, name: &FileName) -> std::io::Result<ByteCount> {
        self.spoil();
        let last = std::mem::take(&mut self.buffer);
        self.put(&last)?;
        self.file.sync_all()?;
        let target = home.join(name.as_str());
        std::fs::create_dir_all(target.parent().unwrap_or(home))?;
        std::fs::rename(&self.spot.bytes, &target)?;
        self.fate = Fate::Finished;
        remove(&self.spot.note);
        Ok(ByteCount::new(std::fs::metadata(&target)?.len()))
    }

    /// Whether any byte is in the file, after a last write of what waits.
    fn has_bytes(&mut self) -> bool {
        let written = self.write_blocks().is_ok();
        written && self.file.metadata().is_ok_and(|found| found.len() > 0)
    }
}

impl Drop for Written {
    fn drop(&mut self) {
        let kept = self.fate == Fate::Kept && self.has_bytes();
        let of_no_use = !kept && self.fate != Fate::Finished;
        of_no_use
            .then_some(&self.spot)
            .into_iter()
            .for_each(Spot::clear);
    }
}

/// A [`Written`] and the claim on the temporary file of its chapter, which it gives back after the
/// last write: also when that is a write a stopped transfer left behind.
#[derive(Debug)]
pub(super) struct Claimed {
    pub(super) written: Written,
    // Dropped after `written`, in the order of the fields.
    pub(super) claim: OwnedMutexGuard<()>,
}

/// Deletes the temporary files of the chapters that are not in `unfinished`, and of those what is not
/// a file with its note.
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
    chapter.is_some_and(|chapter| {
        let spot = Spot::of(root, &chapter);
        let own = *path == spot.bytes || *path == spot.note;
        own && unfinished.contains(&chapter) && spot.is_pair()
    })
}

fn remove(path: &PathBuf) {
    let failed = std::fs::remove_file(path).err();
    let failed = failed.filter(|cause| cause.kind() != ErrorKind::NotFound);
    failed.iter().for_each(note_failure);
}

fn note_failure(cause: &std::io::Error) {
    tracing::warn!(%cause, "a temporary file was not removed");
}
