//! What the header says of the reading (`BOOK-C22`, `BOOK-C23`): where the number of the chapter
//! the button opens comes from, the count, and what a finished book offers.

#![cfg(test)]

use gatuno_book_details::domain::{
    Evidence, Heading, Learned, Primary, ReadCount, Reads, Run, heading,
};
use gatuno_content::{Chapter, ChapterKind, ScrapingStatus, ServerRead};
use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{
    BookPosition, ChapterProgress, ReachedChapter, ReadMark, Save, SyncState, Target,
};

fn named(number: u32) -> ChapterId {
    ChapterId::new(&format!("c0000000-0000-4000-8000-{number:012}")).expect("id")
}

fn book() -> BookId {
    BookId::new("123e4567-e89b-12d3-a456-426614174001").expect("id")
}

fn chapter(number: u32, index: f64) -> Chapter {
    Chapter {
        chapter_id: named(number),
        book_id: book(),
        title: None,
        index,
        language_code: "en".to_owned(),
        kind: ChapterKind::Image,
        status: Some(ScrapingStatus::Ready),
        neighbours: None,
        server_read: ServerRead::Unknown,
    }
}

fn mark(number: u32) -> ReadMark {
    ReadMark {
        book: book(),
        chapter: named(number),
        sync: SyncState::Unsynced,
        revision: 1,
        server_stamp: None,
    }
}

/// Page `page` of the ten of chapter `number`.
fn saved(number: u32, page: u32) -> ChapterProgress {
    let target = Target {
        book: book(),
        chapter: named(number),
        kind: ChapterKind::Image,
        total_pages: Some(10),
    };
    let save = Save {
        target,
        page,
        furthest: page,
    };
    ChapterProgress::after(None, &save)
}

fn position(last: Option<(u32, f64)>, (read, chapters): (u32, Option<u32>)) -> BookPosition {
    let chapter = last.map(|(number, index)| ReachedChapter {
        chapter: named(number),
        number: Some(index),
        language: Some("en".to_owned()),
        total: chapters,
    });
    BookPosition {
        chapter,
        chapters,
        read,
    }
}

/// What the header is made of; nothing known by default.
#[derive(Default)]
struct Case {
    reads: Reads,
    learned: Learned,
    listed: Vec<Chapter>,
    cached: Vec<Chapter>,
    total: Option<u32>,
}

impl Case {
    fn of(&self, primary: Primary) -> Heading {
        let evidence = Evidence {
            progress: &self.reads.progress,
            learned: &self.learned,
            listed: &self.listed,
            run: Run::Unbroken,
            before: &[],
            cached: &self.cached,
        };
        heading(&evidence, (&self.reads, self.total), primary)
    }

    fn number(&self) -> Option<f64> {
        self.of(resume(4)).number
    }
}

fn resume(number: u32) -> Primary {
    Primary::Continue {
        chapter: named(number),
        page: 0,
    }
}

fn start() -> Primary {
    Primary::Start { chapter: named(1) }
}

const fn count(read: u32, total: u32) -> ReadCount {
    ReadCount { read, total }
}

#[test]
fn the_number_is_the_one_of_the_list() {
    let case = Case {
        listed: vec![chapter(3, 3.0), chapter(4, 10.5)],
        ..Case::default()
    };
    assert_eq!(case.number(), Some(10.5));
}

#[test]
fn the_number_of_a_chapter_that_is_only_in_the_cache_is_known() {
    let case = Case {
        cached: vec![chapter(4, 118.0)],
        ..Case::default()
    };
    assert_eq!(case.number(), Some(118.0));
}

#[test]
fn what_the_server_said_of_the_chapter_wins_over_the_list_and_the_cache() {
    let mut case = Case {
        listed: vec![chapter(4, 4.0)],
        cached: vec![chapter(4, 4.0)],
        ..Case::default()
    };
    case.learned.take_chapter(&chapter(4, 5.0));
    assert_eq!(case.number(), Some(5.0));
}

#[test]
fn the_number_the_cards_know_is_used_for_its_chapter_alone() {
    let reads = Reads {
        position: Some(position(Some((4, 42.0)), (0, None))),
        ..Reads::default()
    };
    let case = Case {
        reads,
        ..Case::default()
    };
    assert_eq!(case.number(), Some(42.0));
    assert_eq!(case.of(resume(5)).number, None);
}

#[test]
fn a_number_nothing_says_is_not_made_up() {
    let case = Case {
        listed: vec![chapter(3, 3.0)],
        ..Case::default()
    };
    assert_eq!(case.number(), None);
}

#[test]
fn a_book_not_started_names_its_first_chapter() {
    let case = Case {
        listed: vec![chapter(1, 1.0)],
        total: Some(8),
        ..Case::default()
    };
    let found = case.of(start());
    assert_eq!((found.primary, found.number), (start(), Some(1.0)));
    assert_eq!(found.read, Some(count(0, 8)));
}

#[test]
fn the_count_is_of_the_language_being_read_and_never_above_it() {
    let reads = |read, chapters| Reads {
        position: Some(position(None, (read, chapters))),
        ..Reads::default()
    };
    let counted_of = |reads, total| {
        let case = Case {
            reads,
            total,
            ..Case::default()
        };
        case.of(Primary::Unavailable).read
    };
    assert_eq!(counted_of(reads(3, Some(12)), Some(40)), Some(count(3, 12)));
    assert_eq!(counted_of(reads(3, None), Some(40)), Some(count(3, 40)));
    assert_eq!(counted_of(reads(9, None), Some(4)), Some(count(4, 4)));
    assert_eq!(counted_of(reads(3, None), None), None);
    assert_eq!(counted_of(reads(0, None), Some(0)), None);
}

/// A book of two chapters with `read` of them counted, as marks and the count say.
fn counted(read: u32, marks: &[u32]) -> Case {
    let reads = Reads {
        marks: marks.iter().map(|each| mark(*each)).collect(),
        position: Some(position(None, (read, Some(2)))),
        ..Reads::default()
    };
    Case {
        reads,
        ..Case::default()
    }
}

#[test]
fn a_finished_book_offers_nothing_also_when_a_read_chapter_is_left_open() {
    assert_eq!(counted(2, &[1, 2]).of(resume(1)).primary, Primary::Finished);
    assert_eq!(counted(2, &[1, 2]).of(start()).primary, Primary::Finished);
    let listed = Chapter {
        server_read: ServerRead::Read,
        ..chapter(1, 1.0)
    };
    let case = Case {
        listed: vec![listed],
        ..counted(2, &[])
    };
    assert_eq!(case.of(resume(1)).primary, Primary::Finished);
    let mut case = counted(2, &[]);
    case.reads.progress = vec![saved(1, 9)];
    case.reads.progress.iter_mut().for_each(|row| {
        row.completion = gatuno_progress::Completion::Completed;
    });
    assert_eq!(case.of(resume(1)).primary, Primary::Finished);
}

#[test]
fn a_chapter_that_is_not_read_is_offered_also_when_the_count_is_whole() {
    // The count is older than chapter 3.
    let found = counted(2, &[1, 2]).of(resume(3));
    assert_eq!(found.primary, resume(3));
}

#[test]
fn a_book_with_chapters_left_keeps_its_button() {
    assert_eq!(counted(1, &[1]).of(resume(1)).primary, resume(1));
    assert_eq!(counted(1, &[1]).of(start()).primary, start());
}
