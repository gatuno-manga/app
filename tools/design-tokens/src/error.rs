//! Errors that stop the tool from running at all.

use std::path::PathBuf;

/// A failure that prevents generating or checking; broken rules are reported
/// as violations instead.
#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    /// A file or directory could not be read.
    #[error("cannot read {}: {source}", path.display())]
    Read {
        /// The path that could not be read.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// A generated file could not be written.
    #[error("cannot write {}: {source}", path.display())]
    Write {
        /// The path that could not be written.
        path: PathBuf,
        /// The underlying I/O error.
        source: std::io::Error,
    },
    /// `design.json` is not valid JSON of the expected shape.
    #[error("invalid {}: {source}", path.display())]
    Json {
        /// The file that could not be parsed.
        path: PathBuf,
        /// The parse error.
        source: serde_json::Error,
    },
    /// The design cannot be turned into Kotlin.
    #[error("cannot generate the theme: {reason}")]
    Generate {
        /// Why generation stops.
        reason: String,
    },
}

impl TokenError {
    /// A generation failure with the given reason.
    #[must_use]
    pub fn generate(reason: &str) -> Self {
        Self::Generate {
            reason: reason.to_owned(),
        }
    }
}
