//! What a card says of a position (#954).

#![cfg(test)]

use gatuno_core::ChapterId;
use gatuno_progress::{BookPosition, ReachedChapter, Reading};

fn position(number: Option<f64>, chapters: Option<u32>, read: u32) -> BookPosition {
    let chapter = ReachedChapter {
        chapter: ChapterId::new("c0000000-0000-4000-8000-000000000001").expect("id"),
        number,
        language: None,
        total: chapters,
    };
    BookPosition {
        chapter: Some(chapter),
        chapters,
        read,
    }
}

#[test]
fn the_chapter_reached_of_the_total_while_some_chapter_is_not_read() {
    let said = position(Some(42.0), Some(120), 119).reading();

    let wanted = Reading::Chapter {
        number: 42.0,
        total: Some(120),
    };
    assert_eq!(said, Some(wanted));
}

#[test]
fn with_no_total_the_chapter_alone() {
    let said = position(Some(8.5), None, 3).reading();

    let wanted = Reading::Chapter {
        number: 8.5,
        total: None,
    };
    assert_eq!(said, Some(wanted));
}

#[test]
fn every_chapter_read_is_finished_whatever_the_chapter_reached() {
    assert_eq!(
        position(Some(1.0), Some(12), 12).reading(),
        Some(Reading::Finished)
    );
}

#[test]
fn a_chapter_with_no_number_says_nothing_and_a_count_of_zero_finishes_nothing() {
    assert_eq!(position(None, Some(12), 3).reading(), None);
    assert_eq!(position(None, Some(0), 0).reading(), None);
    let only_marks = BookPosition {
        chapter: None,
        chapters: None,
        read: 3,
    };
    assert_eq!(only_marks.reading(), None);
}
