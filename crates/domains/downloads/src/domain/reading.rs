//! What the reader gets of a downloaded chapter, and the port that supplies the stored manifest.

use std::fmt;
use std::path::{Path, PathBuf};

use gatuno_content::Manifest;
use gatuno_core::ChapterId;

use crate::domain::error::StoreFailure;
use crate::domain::file::{ByteCount, FileName};

/// Whether a chapter can be opened from this device, from its record alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Availability {
    /// There is no finished download.
    #[default]
    NotDownloaded,
    /// The download is done. The files are checked when the chapter is opened, so a done record
    /// whose file was lost still says this until then.
    Downloaded,
}

/// A file of a downloaded chapter, whose path this crate built from the directory, the chapter
/// id and a validated [`FileName`], and whose length matched the record when the chapter was
/// opened.
///
/// The path is for Rust callers only. It does not cross the FFI: the reader asks for a page by
/// chapter and position and Rust opens the file (`docs/architecture/README.md`, "Images").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedFile {
    name: FileName,
    path: PathBuf,
    length: ByteCount,
}

impl DownloadedFile {
    pub(crate) const fn new(name: FileName, path: PathBuf, length: ByteCount) -> Self {
        Self { name, path, length }
    }

    /// The final name inside the chapter directory.
    #[must_use]
    pub const fn name(&self) -> &FileName {
        &self.name
    }

    /// The path of the file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The length stored in the record.
    #[must_use]
    pub const fn length(&self) -> ByteCount {
        self.length
    }
}

/// A chapter that is done and intact: its manifest and its files.
///
/// For an image chapter `files()[n]` is page `n` of the manifest, for a document the one file,
/// and a text chapter has none: its text is in the manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct Downloaded {
    manifest: Manifest,
    files: Vec<DownloadedFile>,
}

impl Downloaded {
    pub(crate) const fn new(manifest: Manifest, files: Vec<DownloadedFile>) -> Self {
        Self { manifest, files }
    }

    /// The manifest stored when the chapter was downloaded.
    #[must_use]
    pub const fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// The files, in page order.
    #[must_use]
    pub fn files(&self) -> &[DownloadedFile] {
        &self.files
    }

    /// The file of page `position`, from 0.
    #[must_use]
    pub fn page(&self, position: usize) -> Option<&DownloadedFile> {
        self.files.get(position)
    }
}

/// Why a done chapter could not be opened. The record is now paused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Damage {
    /// These files are missing or have another length than the record stores.
    Files(Vec<FileName>),
    /// The stored manifest is missing, or does not match the files of the record.
    Manifest,
}

/// What opening a downloaded chapter found. The reader falls back to the online path for
/// anything but [`Opened::Ready`].
#[derive(Debug, Clone, PartialEq)]
pub enum Opened {
    /// The chapter is done and every file is there.
    Ready(Box<Downloaded>),
    /// There is no finished download of the chapter.
    NotDownloaded,
    /// A download that was done is broken (`DOWN-C21`).
    Damaged(Damage),
}

/// The manifests `content` stored, read with no network call.
pub trait StoredManifests: Send + Sync + fmt::Debug {
    /// The stored manifest of a chapter, `None` when there is none.
    ///
    /// # Errors
    /// [`StoreFailure`] when the cache could not answer.
    fn get(&self, chapter: &ChapterId) -> Result<Option<Manifest>, StoreFailure>;
}
