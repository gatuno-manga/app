//! The join of the three domains the screen reads: the chapters of `content`, the progress of
//! `progress` and the download states of `downloads`. A pure function of its inputs.

use std::collections::{HashMap, HashSet};

use gatuno_content::Chapter;
use gatuno_core::ChapterId;
use gatuno_downloads::ByteCount;
use gatuno_progress::{ChapterProgress, Completion};

use crate::domain::model::{ChapterRow, Openable, Reading};
use crate::domain::ports::Reads;
use crate::domain::shelf::{Pick, Saved, tap_of};

/// What the rows are joined from.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'data> {
    /// The chapters loaded, in the order to show.
    pub chapters: &'data [Chapter],
    /// What `progress` holds of the book.
    pub reads: &'data Reads,
    /// The downloads of the book, as they are shown.
    pub downloads: &'data [Saved],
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
    let downloads: HashMap<&ChapterId, &Saved> = inputs
        .downloads
        .iter()
        .map(|each| (&each.chapter, each))
        .collect();
    let marks: HashSet<&ChapterId> = inputs
        .reads
        .marks
        .iter()
        .map(|each| &each.chapter)
        .collect();
    let joined = |chapter: &Chapter| {
        let key = &chapter.chapter_id;
        let mark = marks.get(key).copied();
        let reading = reading_of(progress.get(key).copied(), mark);
        row(chapter, reading, downloads.get(key).copied())
    };
    inputs.chapters.iter().map(joined).collect()
}

fn row(chapter: &Chapter, reading: Reading, saved: Option<&Saved>) -> ChapterRow {
    let openable = Openable::of(chapter.status);
    let tap = tap_of(saved, openable);
    ChapterRow {
        chapter_id: chapter.chapter_id.clone(),
        title: chapter.title.clone(),
        index: chapter.index,
        language_code: chapter.language_code.clone(),
        kind: chapter.kind,
        openable,
        reading,
        open_at: page_of(reading),
        download: saved.map(|each| each.state),
        size: saved.map_or_else(ByteCount::default, |each| each.size),
        tap,
        pick: tap.map_or(Pick::Unavailable, |_| Pick::Unpicked),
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
fn reading_of(kept: Option<&ChapterProgress>, mark: Option<&ChapterId>) -> Reading {
    let page = kept.map_or(0, |row| row.page);
    match kept {
        Some(row) if row.completion == Completion::Completed => Reading::Completed { page },
        Some(row) if row.counts_as_read() => Reading::Read { page },
        _ if mark.is_some() => Reading::Read { page },
        Some(_) => Reading::Started { page },
        None => Reading::Unread,
    }
}
