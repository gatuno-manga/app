//! What the header says of the reading: the number of the chapter the button opens (`BOOK-C22`)
//! and how many chapters are read (`BOOK-C23`). Pure functions of what [`decide`] decided from
//! and of the position `progress` gives, which the book cards show too.
//!
//! [`decide`]: crate::domain::decide

use gatuno_content::{Chapter, ServerRead};
use gatuno_core::ChapterId;
use gatuno_progress::{BookPosition, Completion};

use crate::domain::action::Evidence;
use crate::domain::model::{Primary, ReadCount};
use crate::domain::ports::Reads;

/// The button and the count.
#[derive(Debug, Clone, PartialEq)]
pub struct Heading {
    /// The primary action: none for a finished book, whatever was decided.
    pub primary: Primary,
    /// The number of the chapter the button opens; `None` when nothing here says it.
    pub number: Option<f64>,
    /// "N of M read"; `None` when the number of chapters is not known.
    pub read: Option<ReadCount>,
}

/// The header of a book with `total` chapters, as the book says it, whose button would be
/// `primary`.
#[must_use]
pub fn heading(
    evidence: &Evidence<'_>,
    (reads, total): (&Reads, Option<u32>),
    primary: Primary,
) -> Heading {
    let position = reads.position.as_ref();
    let read = read_count(position, total);
    let all_read = read.is_some_and(|count| count.read >= count.total);
    let primary = match primary {
        Primary::Start { .. } if all_read => Primary::Finished,
        // A chapter that is not read is offered also with the count whole: the number of
        // chapters can be older than a chapter that was released.
        Primary::Continue { chapter, .. } if all_read && is_read(evidence, reads, &chapter) => {
            Primary::Finished
        }
        other => other,
    };
    let number = match &primary {
        Primary::Start { chapter } | Primary::Continue { chapter, .. } => {
            number_of(evidence, position, chapter)
        }
        _ => None,
    };
    Heading {
        primary,
        number,
        read,
    }
}

/// The count of the cards of `progress`, and for a book with no progress none of its chapters.
fn read_count(position: Option<&BookPosition>, total: Option<u32>) -> Option<ReadCount> {
    let total = position
        .and_then(|each| each.chapters)
        .or(total)
        .filter(|all| *all > 0)?;
    let read = position.map_or(0, |each| each.read).min(total);
    Some(ReadCount { read, total })
}

/// What the server said in this screen, then the list, then the cache, then what the cards know
/// of the chapter read last.
fn number_of(
    evidence: &Evidence<'_>,
    position: Option<&BookPosition>,
    chapter: &ChapterId,
) -> Option<f64> {
    let kept = || find(evidence, chapter).map(|each| each.index);
    let reached = || {
        let last = position?.chapter.as_ref()?;
        (last.chapter == *chapter).then_some(last.number)?
    };
    evidence
        .learned
        .number(chapter)
        .or_else(kept)
        .or_else(reached)
}

fn is_read(evidence: &Evidence<'_>, reads: &Reads, chapter: &ChapterId) -> bool {
    let marked = reads.marks.iter().any(|mark| mark.chapter == *chapter);
    let completed = reads
        .progress
        .iter()
        .any(|row| row.chapter == *chapter && row.completion == Completion::Completed);
    let listed = find(evidence, chapter).is_some_and(|each| each.server_read == ServerRead::Read);
    marked || completed || listed
}

fn find<'data>(evidence: &Evidence<'data>, wanted: &ChapterId) -> Option<&'data Chapter> {
    let mut all = evidence.listed.iter().chain(evidence.cached);
    all.find(|each| each.chapter_id == *wanted)
}
