//! The files of the download directory, read from their metadata.

use std::path::PathBuf;

use gatuno_core::ChapterId;

use crate::domain::{ByteCount, FileName, Files};

/// The download directory: a chapter's files live in `<root>/<chapter id>/<final name>`. Writing
/// them is the file transfer's; this reads.
#[derive(Debug, Clone)]
pub struct DiskFiles {
    root: PathBuf,
}

impl DiskFiles {
    /// The files under `root`.
    #[must_use]
    pub const fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

impl Files for DiskFiles {
    fn length(&self, chapter: &ChapterId, name: &FileName) -> Option<ByteCount> {
        let path = self.root.join(chapter.as_str()).join(name.as_str());
        let metadata = std::fs::metadata(path).ok()?;
        metadata.is_file().then(|| ByteCount::new(metadata.len()))
    }
}
