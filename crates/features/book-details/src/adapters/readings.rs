//! The ports over `progress` and `downloads`.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{Downloads, State};
use gatuno_progress::{Progress, Scope};

use crate::domain::{Readings, Reads, States};

/// Reads the progress of a book through [`Progress`].
#[derive(Debug, Clone)]
pub struct StoredReadings {
    progress: Arc<Progress>,
}

impl StoredReadings {
    /// The port over `progress`.
    #[must_use]
    pub const fn new(progress: Arc<Progress>) -> Self {
        Self { progress }
    }
}

impl Readings for StoredReadings {
    fn scope(&self) -> Scope {
        self.progress.scope()
    }

    fn of_book(&self, scope: &Scope, book: &BookId) -> Reads {
        let user = scope.user();
        // A store that cannot answer shows the chapters as unread, not an error.
        Reads {
            progress: self.progress.book_progress(user, book).unwrap_or_default(),
            marks: self.progress.read_marks(user, book).unwrap_or_default(),
        }
    }
}

/// Reads the download states of a book through [`Downloads`].
#[derive(Debug, Clone)]
pub struct DownloadStates {
    downloads: Arc<Downloads>,
}

impl DownloadStates {
    /// The port over `downloads`.
    #[must_use]
    pub const fn new(downloads: Arc<Downloads>) -> Self {
        Self { downloads }
    }
}

impl States for DownloadStates {
    fn of_book(&self, book: &BookId) -> Vec<(ChapterId, State)> {
        self.downloads.chapter_states(book).unwrap_or_default()
    }
}
