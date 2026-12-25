//! The join of the three domains the screen reads: the chapters of `content`, the progress of
//! `progress` and the download states of `downloads`. A pure function of its inputs.

use std::collections::HashMap;
use std::fmt;

use gatuno_content::Chapter;
use gatuno_core::ChapterId;
use gatuno_downloads::State;
use gatuno_progress::{ChapterProgress, Completion, ReadMark};

use crate::domain::model::{ChapterRow, First, Follow, Openable, Primary, Reading};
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

/// What the primary action reads besides the progress.
pub trait Knowledge: fmt::Debug {
    /// The chapter after `chapter`, as far as the screen knows it.
    fn follow(&self, chapter: &ChapterId) -> Follow;

    /// Whether `chapter` can be opened; a chapter nothing is known of can.
    fn openable(&self, chapter: &ChapterId) -> Openable;
}

/// What [`primary`] decides from.
#[derive(Debug, Clone, Copy)]
pub struct Context<'data> {
    /// The chapter saved last.
    pub last: Option<&'data ChapterProgress>,
    /// The first chapter of the book.
    pub first: &'data First,
    /// What else is known of the chapters.
    pub know: &'data dyn Knowledge,
}

/// The primary action (`BOOK-C13`).
///
/// With no progress it starts at the real first chapter, which only the server says, whatever
/// order or pages are shown; until it is known there is nothing to offer. A chapter being read
/// is continued at its saved page. A completed chapter is never offered again: the action is
/// the chapter after it, nothing until that is known, or [`Primary::Finished`] when there is
/// none. A chapter that cannot be opened is never offered.
#[must_use]
pub fn primary(context: &Context<'_>) -> Primary {
    match context.last {
        None => start(context.first),
        Some(row) if row.completion == Completion::Completed => after(context, &row.chapter),
        Some(row) => resume(context, row),
    }
}

fn start(first: &First) -> Primary {
    match first {
        First::Ready(chapter) => Primary::Start {
            chapter: chapter.clone(),
        },
        First::Unknown | First::NotOpenable => Primary::Unavailable,
    }
}

fn resume(context: &Context<'_>, row: &ChapterProgress) -> Primary {
    match context.know.openable(&row.chapter) {
        Openable::Ready => Primary::Continue {
            chapter: row.chapter.clone(),
            page: row.page,
        },
        Openable::NotReady(_) => Primary::Unavailable,
    }
}

fn after(context: &Context<'_>, done: &ChapterId) -> Primary {
    match context.know.follow(done) {
        Follow::Unknown => Primary::Unavailable,
        Follow::Last => Primary::Finished,
        Follow::Next(next) => match context.know.openable(&next) {
            Openable::Ready => Primary::Continue {
                chapter: next,
                page: 0,
            },
            Openable::NotReady(_) => Primary::Unavailable,
        },
    }
}
