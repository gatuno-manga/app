//! The join of the three domains the screen reads: the chapters of `content`, the progress of
//! `progress` and the download states of `downloads`. A pure function of its inputs.

use std::collections::{HashMap, HashSet};

use gatuno_content::{Chapter, ChapterKind, ChapterPage, ServerRead};
use gatuno_core::ChapterId;
use gatuno_downloads::ByteCount;
use gatuno_progress::{ChapterProgress, Completion, ReadMark, SyncState};

use crate::domain::group::Group;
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
        let mark = Mark::of(chapter.server_read, marks.get(key).copied());
        let place = Place::of(progress.get(key).copied(), (chapter.kind, mark));
        row(chapter, place, downloads.get(key).copied())
    };
    inputs.chapters.iter().map(joined).collect()
}

/// The marks the server had and took back (`BOOK-C25`): `page` lists their chapters as not read.
///
/// `sent` are the marks as they were before the request: one sent
/// while the request ran can be newer than the answer, so it is not among them.
#[must_use]
pub fn taken_back(sent: &[ReadMark], page: &ChapterPage) -> Vec<ReadMark> {
    let listed = page.chapters.iter();
    let unread: HashSet<&ChapterId> = listed
        .filter(|each| each.server_read == ServerRead::Unread)
        .map(|each| &each.chapter_id)
        .collect();
    let gone = |mark: &&ReadMark| mark.sync == SyncState::Synced && unread.contains(&mark.chapter);
    sent.iter().filter(gone).cloned().collect()
}

/// Whether a chapter is marked read, here or on the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    None,
    Marked,
}

impl Mark {
    /// A mark of this device counts whatever the list says: it waits to be sent, or no list asked
    /// for after it was sent took it back.
    const fn of(server: ServerRead, local: Option<&ChapterId>) -> Self {
        match (server, local) {
            (ServerRead::Read, _) | (_, Some(_)) => Self::Marked,
            (ServerRead::Unread | ServerRead::Unknown, None) => Self::None,
        }
    }
}

/// What a row says of the progress of its chapter, and the page it opens at.
#[derive(Debug, Clone, Copy)]
struct Place {
    reading: Reading,
    open_at: u32,
}

impl Place {
    fn of(kept: Option<&ChapterProgress>, (kind, mark): (ChapterKind, Mark)) -> Self {
        Self {
            reading: reading_of(kept, (kind, mark)),
            open_at: kept.map_or(0, |row| row.resume_page(kind)),
        }
    }
}

fn row(chapter: &Chapter, place: Place, saved: Option<&Saved>) -> ChapterRow {
    let openable = Openable::of(chapter.status);
    let tap = tap_of(saved, openable);
    ChapterRow {
        chapter_id: chapter.chapter_id.clone(),
        title: chapter.title.clone(),
        index: chapter.index,
        language_code: chapter.language_code.clone(),
        kind: chapter.kind,
        openable,
        reading: place.reading,
        open_at: place.open_at,
        download: saved.map(|each| each.state),
        size: saved.map_or_else(ByteCount::default, |each| each.size),
        tap,
        pick: tap.map_or(Pick::Unavailable, |_| Pick::Unpicked),
        group: Group::default(),
    }
}

/// What a row says of the progress of its chapter and its read mark (`BOOK-C15`): completed
/// wins, then read (far enough, or marked), then started. A text chapter is not read by how far
/// its pages got.
fn reading_of(kept: Option<&ChapterProgress>, (kind, mark): (ChapterKind, Mark)) -> Reading {
    let page = kept.map_or(0, |row| row.page);
    match kept {
        Some(row) if row.completion == Completion::Completed => Reading::Completed { page },
        Some(row) if row.counts_as_read(kind) => Reading::Read { page },
        _ if mark == Mark::Marked => Reading::Read { page },
        Some(_) => Reading::Started { page },
        None => Reading::Unread,
    }
}
