//! The files of a chapter: their final names, and the length of each once complete.

/// A length in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct ByteCount(u64);

impl ByteCount {
    /// A length.
    #[must_use]
    pub const fn new(bytes: u64) -> Self {
        Self(bytes)
    }

    /// The bytes.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The sum of two lengths; a sum that does not fit is the largest length.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

/// The name text is not a relative path made of plain segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a relative file name")]
pub struct InvalidFileName;

/// The final name of a file inside the directory of its chapter, as `pages/0001.webp` or
/// `document.pdf`: a relative path whose segments are not empty, `.` or `..`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FileName(String);

impl FileName {
    /// Checks and keeps a name.
    ///
    /// # Errors
    /// [`InvalidFileName`] for an empty name, an absolute path, a backslash, a NUL, or a segment
    /// that is empty, `.` or `..`.
    pub fn new(text: &str) -> Result<Self, InvalidFileName> {
        let plain = |segment: &str| !matches!(segment, "" | "." | "..");
        let clean = !text.contains(['\\', '\0']) && text.split('/').all(plain);
        clean.then(|| Self(text.to_owned())).ok_or(InvalidFileName)
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One file of a chapter: its final name and, once it is complete, its length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRecord {
    /// The final name.
    pub name: FileName,
    /// The length in bytes, stored when the file got its final name; `None` before.
    pub length: Option<ByteCount>,
}

/// A file that has its final name, and the length it ended with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// The final name.
    pub name: FileName,
    /// The length in bytes.
    pub length: ByteCount,
}
