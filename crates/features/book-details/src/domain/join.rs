//! The join of the three domains the screen reads: the chapters of `content`, the progress of
//! `progress` and the download states of `downloads`. A pure function of its inputs.

use std::collections::HashMap;

use gatuno_content::Chapter;
use gatuno_core::ChapterId;
use gatuno_downloads::State;
use gatuno_progress::{ChapterProgress, Completion, ReadMark};

use crate::domain::model::{ChapterRow, Openable, Primary, Reading};
use crate::domain::ports::Reads;

/// What the rows are joined from.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'data> {
    /// The chapters loaded, in the order to show.
    pub chapters: &'data [Chapter],
    /// What `progress` holds of the book.
    pub reads: &'data Reads,
    /// The download states of the book.
    pub downloads: &'data [(ChapterId, State)],
}

/// One row for each chapter, in the order of the chapters.
#[must_use]
pub fn rows(inputs: &Inputs<'_>) -> Vec<ChapterRow> {
    let progress: HashMap<&ChapterId, &ChapterProgress> = inputs
        .reads
        .progress
        .iter()
        .map(|each| (&each.chapter, each))
        .collect();
    let downloads: HashMap<&ChapterId, State> = inputs
        .downloads
        .iter()
        .map(|(chapter, state)| (chapter, *state))
        .collect();
    let marks = &inputs.reads.marks;
    let joined = |chapter: &Chapter| {
        let key = &chapter.chapter_id;
        let mark = marks.iter().find(|each| each.chapter == *key);
        let reading = reading_of(progress.get(key).copied(), mark);
        row(chapter, reading, downloads.get(key).copied())
    };
    inputs.chapters.iter().map(joined).collect()
}

fn row(chapter: &Chapter, reading: Reading, download: Option<State>) -> ChapterRow {
    ChapterRow {
        chapter_id: chapter.chapter_id.clone(),
        title: chapter.title.clone(),
        index: chapter.index,
        language_code: chapter.language_code.clone(),
        kind: chapter.kind,
        openable: Openable::of(chapter.status),
        reading,
        open_at: page_of(reading),
        download,
    }
}

const fn page_of(reading: Reading) -> u32 {
    match reading {
        Reading::Unread => 0,
        Reading::Started { page } | Reading::Read { page } | Reading::Completed { page } => page,
    }
}

/// What a row says of the progress of its chapter and its read mark (`BOOK-C15`): completed
/// wins, then read (far enough, or marked), then started.
fn reading_of(kept: Option<&ChapterProgress>, mark: Option<&ReadMark>) -> Reading {
    let page = kept.map_or(0, |row| row.page);
    match kept {
        Some(row) if row.completion == Completion::Completed => Reading::Completed { page },
        Some(row) if row.counts_as_read() => Reading::Read { page },
        _ if mark.is_some() => Reading::Read { page },
        Some(_) => Reading::Started { page },
        None => Reading::Unread,
    }
}

/// The primary action (`BOOK-C13`). `last` is the chapter last saved; `cached_next` is the chapter
/// after a chapter when the cache knows it, for a chapter the list has not loaded.
///
/// With no progress it starts at the openable chapter of the lowest index among those loaded.
/// With a completed last chapter it continues at the openable chapter after it, else at it.
#[must_use]
pub fn primary(
    rows: &[ChapterRow],
    last: Option<&ChapterProgress>,
    cached_next: &dyn Fn(&ChapterId) -> Option<ChapterId>,
) -> Primary {
    match last {
        None => first(rows).map_or(Primary::Unavailable, |chapter| Primary::Start { chapter }),
        Some(row) if row.completion == Completion::Completed => Primary::Continue {
            chapter: after(rows, &row.chapter, cached_next).unwrap_or_else(|| row.chapter.clone()),
            page: 0,
        },
        Some(row) => Primary::Continue {
            chapter: row.chapter.clone(),
            page: row.page,
        },
    }
}

fn ready(rows: &[ChapterRow]) -> impl Iterator<Item = &ChapterRow> {
    rows.iter().filter(|row| row.openable == Openable::Ready)
}

fn first(rows: &[ChapterRow]) -> Option<ChapterId> {
    let lowest = ready(rows).min_by(|left, right| left.index.total_cmp(&right.index));
    lowest.map(|row| row.chapter_id.clone())
}

fn after(
    rows: &[ChapterRow],
    chapter: &ChapterId,
    cached_next: &dyn Fn(&ChapterId) -> Option<ChapterId>,
) -> Option<ChapterId> {
    let index = rows
        .iter()
        .find(|row| row.chapter_id == *chapter)
        .map(|row| row.index);
    let higher = index.and_then(|above| {
        ready(rows)
            .filter(|row| row.index > above)
            .min_by(|left, right| left.index.total_cmp(&right.index))
    });
    higher
        .map(|row| row.chapter_id.clone())
        .or_else(|| cached_next(chapter))
}
