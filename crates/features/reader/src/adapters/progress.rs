//! The reader's port over the `progress` crate.

use std::sync::Arc;

use gatuno_content::ChapterKind;
use gatuno_core::ChapterId;
use gatuno_progress::{
    Attendance, ChapterProgress, ChapterRef, Completion, Held, Opening, Operation, Progress, Save,
    Target, WriteError, counts_as_read,
};

use crate::domain::{
    Attending, ContentType, Following, News, Opened, ProgressLog, ProgressWriter, Reached,
    ReadState, ReportFailure, Source, TextReach,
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
            progress: Arc::clone(&self.progress),
            operation: self.progress.begin(),
        })
    }

    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress> {
        let scope = self.progress.scope();
        self.progress.progress(scope.user(), chapter).ok()?
    }

    fn follow(&self, chapter: &ChapterId) -> Option<Box<dyn Following>> {
        let scope = self.progress.scope();
        Some(Box::new(Followed(self.progress.follow(&scope, chapter))))
    }

    fn opened(&self) {
        self.progress.opened();
    }

    fn send_now(&self) {
        self.progress.send_now();
    }
}

#[derive(Debug)]
struct Followed(Opening);

impl Following for Followed {
    fn news(&mut self) -> News<'_> {
        Box::pin(self.0.news())
    }

    fn seen(&mut self) -> Held {
        self.0.seen()
    }

    fn attendance(&self) -> Box<dyn Attending> {
        Box::new(Attended(self.0.attendance()))
    }
}

#[derive(Debug)]
struct Attended(Attendance);

impl Attending for Attended {
    fn left(&self) {
        self.0.left();
    }

    fn back(&self) {
        self.0.back();
    }
}

#[derive(Debug)]
struct Writer {
    progress: Arc<Progress>,
    operation: Operation,
}

impl ProgressWriter for Writer {
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let first = self.operation.open(&save_of(reached)).map_err(failure)?;
        let read = first.map(|row| read_state(&row, reached));
        Ok(read.map_or(Opened::Again, Opened::First))
    }

    fn take_over(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let first = self.operation.take_over(&save_of(reached));
        let read = first.map_err(failure)?.map(|row| read_state(&row, reached));
        Ok(read.map_or(Opened::Again, Opened::First))
    }

    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure> {
        let row = self.operation.save(&save_of(reached)).map_err(failure)?;
        Ok(read_state(&row, reached))
    }

    fn show_only(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let user = self.operation.scope().user();
        let kept = self.progress.progress(user, &reached.chapter);
        let kept = kept.map_err(|fault| ReportFailure::Failed(fault.to_string()))?;
        match kept {
            Some(row) if stays(&row, reached) => Ok(Opened::Again),
            _ => self.save(reached).map(Opened::First),
        }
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

/// Whether showing a chapter leaves its row: a completed one, and, for a downloaded copy, one
/// made on a longer chapter, whose pages replaced those of the copy (#983): showing all of the
/// copy is not a move from there.
fn stays(row: &ChapterProgress, reached: &Reached) -> bool {
    let longer = |total| row.page >= total || row.total_pages.is_some_and(|kept| kept > total);
    let older = reached.source == Source::Downloaded && reached.total_pages.is_some_and(longer);
    row.completion == Completion::Completed || older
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
        furthest: furthest_of(reached),
    }
}

/// What completes the chapter. For a text chapter `progress` takes the number of pages as "the
/// end was reached", and no page as that.
fn furthest_of(reached: &Reached) -> u32 {
    match (reached.content_type, reached.reach) {
        (ContentType::Text, TextReach::End) => reached.total_pages.unwrap_or(reached.page),
        (ContentType::Text, _) => reached.page,
        _ => reached.furthest,
    }
}

const fn kind_of(content: ContentType) -> ChapterKind {
    match content {
        ContentType::Image => ChapterKind::Image,
        ContentType::Text => ChapterKind::Text,
        ContentType::Document => ChapterKind::Document,
    }
}

/// Whether the chapter is read, by the furthest page reached and not only by the kept one; a
/// text chapter by how much of it was read.
fn read_state(row: &ChapterProgress, reached: &Reached) -> ReadState {
    let furthest = reached.furthest.max(row.page);
    let read = match reached.content_type {
        ContentType::Text => {
            row.completion == Completion::Completed || reached.reach >= TextReach::Most
        }
        _ => counts_as_read(furthest, row.total_pages.unwrap_or(0), row.completion),
    };
    if read {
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
