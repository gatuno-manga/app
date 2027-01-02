//! The reader's port over the `progress` crate.

use std::sync::Arc;

use gatuno_content::ChapterKind;
use gatuno_core::ChapterId;
use gatuno_progress::{ChapterProgress, ChapterRef, Operation, Progress, Save, Target, WriteError};

use crate::domain::{
    ContentType, Opened, ProgressLog, ProgressWriter, Reached, ReadState, ReportFailure,
};

/// Reports to [`Progress`].
#[derive(Debug, Clone)]
pub struct StoredReports {
    progress: Arc<Progress>,
}

impl StoredReports {
    /// The port over `progress`.
    #[must_use]
    pub const fn new(progress: Arc<Progress>) -> Self {
        Self { progress }
    }
}

impl ProgressLog for StoredReports {
    fn begin(&self) -> Arc<dyn ProgressWriter> {
        Arc::new(Writer {
            operation: self.progress.begin(),
        })
    }

    fn resume_page(&self, chapter: &ChapterId) -> Option<u32> {
        let scope = self.progress.scope();
        let row = self.progress.progress(scope.user(), chapter).ok()??;
        Some(row.resume_page())
    }
}

#[derive(Debug)]
struct Writer {
    operation: Operation,
}

impl ProgressWriter for Writer {
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let first = self.operation.open(&save_of(reached)).map_err(failure)?;
        Ok(first.map_or(Opened::Again, |row| Opened::First(read_state(&row))))
    }

    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure> {
        let row = self.operation.save(&save_of(reached)).map_err(failure)?;
        Ok(read_state(&row))
    }

    fn mark_read(&self, reached: &Reached) -> Result<(), ReportFailure> {
        let chapter = ChapterRef {
            book: reached.book.clone(),
            chapter: reached.chapter.clone(),
        };
        self.operation
            .mark_read(&chapter)
            .map(|_| ())
            .map_err(failure)
    }
}

fn save_of(reached: &Reached) -> Save {
    Save {
        target: Target {
            book: reached.book.clone(),
            chapter: reached.chapter.clone(),
            kind: kind_of(reached.content_type),
            total_pages: reached.total_pages,
        },
        page: reached.page,
    }
}

const fn kind_of(content: ContentType) -> ChapterKind {
    match content {
        ContentType::Image => ChapterKind::Image,
        ContentType::Text => ChapterKind::Text,
        ContentType::Document => ChapterKind::Document,
    }
}

fn read_state(row: &ChapterProgress) -> ReadState {
    if row.counts_as_read() {
        ReadState::Read
    } else {
        ReadState::Unread
    }
}

fn failure(error: WriteError) -> ReportFailure {
    match error {
        WriteError::Cancelled => ReportFailure::Stopped,
        WriteError::Stale => ReportFailure::Superseded,
        WriteError::Store(fault) => ReportFailure::Failed(fault.to_string()),
    }
}
