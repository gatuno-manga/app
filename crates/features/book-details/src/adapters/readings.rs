//! The port over `progress`.

use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_progress::{Progress, Scope};

use crate::domain::{Readings, Reads};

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
