//! Errors that stop the architecture checks from running at all.

use std::path::PathBuf;

/// A failure that prevents checking; rule breaks are violations instead.
#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    /// A file or directory could not be read.
    #[error("cannot read {}: {source}", path.display())]
    Read {
        /// The path that could not be read.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// A manifest is not valid TOML.
    #[error("invalid manifest {}: {source}", path.display())]
    Manifest {
        /// The manifest that could not be parsed.
        path: PathBuf,
        /// The parse error.
        source: toml::de::Error,
    },
    /// `architecture.toml` is not a valid table.
    #[error("invalid {}: {reason}", crate::table::TABLE_FILE)]
    Table {
        /// Why the table is rejected.
        reason: String,
    },
    /// arch-lint rejected its configuration or failed while analysing.
    #[error("arch-lint failed: {reason}")]
    ArchLint {
        /// The failure reported by arch-lint.
        reason: String,
    },
}
