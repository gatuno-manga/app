//! The port over `progress`.

use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_progress::{Progress, ReadMark, Scope};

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
        let position = self.progress.positions(user, std::slice::from_ref(book));
        Reads {
            position: position.ok().and_then(|mut found| found.remove(book)),
            progress: self.progress.book_progress(user, book).unwrap_or_default(),
            marks: self.progress.read_marks(user, book).unwrap_or_default(),
        }
    }

    fn forget(&self, scope: &Scope, marks: &[ReadMark]) {
        // `progress` logs a store that failed. The next list asks for the same again.
        self.progress
            .drop_sent_marks(scope, marks)
            .unwrap_or_default();
    }
}
