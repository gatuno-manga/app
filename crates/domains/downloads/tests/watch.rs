//! The watchable state of a chapter and summary of a book, with progress.

#![cfg(test)]

pub mod common;

use gatuno_downloads::{
    Event, Failure, Held, Progress, Request, Selection, State, Summary, Tally, Waiting,
};

use common::{AKIRA, book, chapter, run, shelved};

#[test]
fn a_chapter_is_watched_through_its_states_with_progress() {
    let fixture = shelved();
    let mut watch = fixture.downloads.watch_chapter(&chapter(1));
    assert_eq!(watch.current(), None);
    let selection = Selection::Chapters(vec![chapter(1)]);
    fixture.request(Request::Download, &selection);
    assert_eq!(run(watch.changed()), Some(Some(State::QUEUED)));
    fixture.report(1, Event::Started);
    let half = Progress::new(1, 2);
    fixture.report(1, Event::Advanced(half));
    let latest = run(watch.changed()).expect("value");
    assert!(matches!(latest, Some(State::Running(_))));
    assert_eq!(watch.current(), Some(State::Running(half)));
}

/// The three chapters of the book queued, one running, one held, one failed.
fn busy() -> (common::Fixture, Progress) {
    let fixture = shelved();
    fixture.request(Request::Download, &Selection::Book(book(AKIRA)));
    fixture.report(1, Event::Started);
    let half = Progress::new(1, 4);
    fixture.report(1, Event::Advanced(half));
    fixture.report(2, Event::Blocked(Waiting::Connection));
    fixture.report(3, Event::Stopped(Failure::Unknown));
    (fixture, half)
}

#[test]
fn a_book_summary_counts_states_causes_and_progress() {
    let (fixture, half) = busy();
    let expected = Summary {
        chapters: Tally {
            queued: 1,
            running: 1,
            failed: 1,
            ..Tally::default()
        },
        held: Held {
            connection: 1,
            ..Held::default()
        },
        progress: half,
    };
    assert_eq!(fixture.downloads.summary(&book(AKIRA)), Ok(expected));
    assert_eq!(
        fixture.downloads.watch_book(&book(AKIRA)).current(),
        expected
    );
}

#[test]
fn a_watcher_of_another_chapter_is_not_woken_by_a_change_that_leaves_its_value() {
    let fixture = shelved();
    let mut watch = fixture.downloads.watch_chapter(&chapter(3));
    let selection = Selection::Chapters(vec![chapter(1)]);
    fixture.request(Request::Download, &selection);
    let timeout = std::time::Duration::from_millis(100);
    let waited = run(async { tokio::time::timeout(timeout, watch.changed()).await });
    assert!(waited.is_err());
}

#[test]
fn the_chapter_states_of_a_book_are_read_and_watched_in_the_order_queued() {
    let fixture = shelved();
    let mut watch = fixture.downloads.watch_chapter_states(&book(AKIRA));
    assert_eq!(watch.current(), Vec::new());
    let selection = Selection::Chapters(vec![chapter(2), chapter(1)]);
    fixture.request(Request::Download, &selection);
    let queued = vec![(chapter(2), State::QUEUED), (chapter(1), State::QUEUED)];
    assert_eq!(
        fixture.downloads.chapter_states(&book(AKIRA)),
        Ok(queued.clone())
    );
    assert_eq!(watch.current(), queued);
    fixture.report(1, Event::Started);
    let latest = run(watch.changed()).expect("value");
    assert_eq!(
        latest.get(1),
        Some(&(chapter(1), State::Running(Progress::EMPTY)))
    );
}
