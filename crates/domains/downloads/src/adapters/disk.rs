//! The files of the download directory: their metadata, and the sweeps.

use std::path::{Path, PathBuf};

use gatuno_core::ChapterId;
use rustix::fs::statvfs;

use crate::adapters::partial::{Spot, prune};
use crate::domain::{ByteCount, FileName, Files};

/// The directory of the temporary files, inside the download directory. A chapter directory is
/// named for a chapter id, which never starts with a dot, so the two cannot meet.
pub(super) const PARTIAL: &str = ".partial";

/// The download directory: a chapter's files live in `<root>/<chapter id>/<final name>`, and a
/// file being written in `<root>/.partial/`. Writing them is the [`crate::DiskSink`]'s; this
/// reads and sweeps.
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

    fn entries(&self) -> impl Iterator<Item = std::fs::DirEntry> {
        std::fs::read_dir(&self.root)
            .into_iter()
            .flatten()
            .flatten()
    }
}

/// The free space of the disk that holds `directory`, or will once it is made.
pub(super) fn free_at(directory: &Path) -> Option<ByteCount> {
    let existing = directory.ancestors().find(|path| path.exists())?;
    let found = statvfs(existing).ok()?;
    Some(ByteCount::new(
        found.f_bavail.saturating_mul(found.f_frsize),
    ))
}

/// Removes a directory with what it holds; one that is not there is not a failure.
fn remove_tree(path: &Path) {
    let removed = std::fs::remove_dir_all(path);
    let failed = removed
        .err()
        .filter(|cause| cause.kind() != std::io::ErrorKind::NotFound);
    failed.iter().for_each(note);
}

fn note(cause: &std::io::Error) {
    tracing::warn!(%cause, "a download file or directory was not removed");
}

/// Adds to `found` the files under `directory`, named from the directory of the chapter. A link
/// is a file: it is not followed.
fn walk(directory: &Path, prefix: &str, found: &mut Vec<FileName>) {
    let entries = std::fs::read_dir(directory);
    for entry in entries.into_iter().flatten().flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        visit(&entry, &name, found);
    }
}

fn visit(entry: &std::fs::DirEntry, name: &str, found: &mut Vec<FileName>) {
    if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
        walk(&entry.path(), &format!("{name}/"), found);
    } else {
        found.extend(FileName::new(name).ok());
    }
}

fn is_listed(entry: &std::fs::DirEntry, listed: &[ChapterId]) -> bool {
    let name = entry.file_name();
    let text = name.to_string_lossy();
    ChapterId::new(&text).map_or(true, |each| listed.contains(&each))
}

impl Files for DiskFiles {
    fn path(&self, chapter: &ChapterId, name: &FileName) -> PathBuf {
        self.root.join(chapter.as_str()).join(name.as_str())
    }

    fn length(&self, chapter: &ChapterId, name: &FileName) -> Option<ByteCount> {
        let path = self.path(chapter, name);
        // `symlink_metadata` does not follow a link: a symlink or a directory under the final
        // name is not a file this crate wrote, so it counts as missing.
        let metadata = std::fs::symlink_metadata(path).ok()?;
        metadata.is_file().then(|| ByteCount::new(metadata.len()))
    }

    fn remove_temporaries(&self, unfinished: &[ChapterId]) {
        prune(&self.root, unfinished);
    }

    fn remove_unlisted(&self, listed: &[ChapterId]) {
        self.entries()
            .filter(|entry| !is_listed(entry, listed))
            .for_each(|entry| remove_tree(&entry.path()));
    }

    fn remove_chapter(&self, chapter: &ChapterId) {
        remove_tree(&self.root.join(chapter.as_str()));
        Spot::of(&self.root, chapter).clear();
    }

    fn names(&self, chapter: &ChapterId) -> Vec<FileName> {
        let mut found = Vec::new();
        walk(&self.root.join(chapter.as_str()), "", &mut found);
        found
    }

    fn remove_file(&self, chapter: &ChapterId, name: &FileName) {
        let removed = std::fs::remove_file(self.path(chapter, name));
        let failed = removed
            .err()
            .filter(|cause| cause.kind() != std::io::ErrorKind::NotFound);
        failed.iter().for_each(note);
    }

    fn free(&self) -> Option<ByteCount> {
        free_at(&self.root)
    }
}
