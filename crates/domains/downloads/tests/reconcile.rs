//! The reconcile of the start: records against the files on disk (`DOWN-O4`, `DOWN-C21`), and the
//! queue surviving a restart.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use gatuno_content::Content;
use gatuno_core::ChapterId;
use gatuno_downloads::{
    Downloads, Event, Progress, Queued, Reconciled, Request, Selection, State, Waiting,
};
use gatuno_store::{Database, Migrations};

use common::{AKIRA, Fixture, Server, book, chapter, name, shelved, write_file};

const PAGES: [(&str, usize); 2] = [("pages/0001.webp", 10), ("pages/0002.webp", 20)];

/// Chapter `number` queued, planned with two pages written to disk, and done.
fn done(fixture: &Fixture, number: u32) -> ChapterId {
    fixture.queue(&[number]);
    fixture.report(number, Event::Started);
    fixture.store_files(number, &PAGES);
    fixture.report(number, Event::Finished);
    chapter(number)
}

fn state_of(fixture: &Fixture, target: &ChapterId) -> Option<State> {
    fixture.downloads.state(target).expect("state")
}

fn reconciled(fixture: &Fixture) -> Reconciled {
    fixture.downloads.reconcile().expect("reconcile")
}

fn page(fixture: &Fixture, target: &ChapterId, text: &str) -> std::path::PathBuf {
    fixture.path(target, &name(text))
}

#[test]
fn a_done_chapter_with_all_its_files_stays_done() {
    let fixture = shelved();
    let target = done(&fixture, 1);
    assert_eq!(reconciled(&fixture), Reconciled::default());
    assert_eq!(state_of(&fixture, &target), Some(State::Done));
}

#[test]
fn a_done_chapter_with_a_missing_file_becomes_paused() {
    let fixture = shelved();
    let target = done(&fixture, 1);
    std::fs::remove_file(page(&fixture, &target, "pages/0001.webp")).expect("remove");
    let outcome = reconciled(&fixture);
    assert_eq!(
        outcome,
        Reconciled {
            paused: 1,
            planned_again: 0
        }
    );
    assert_eq!(state_of(&fixture, &target), Some(State::Paused));
}

#[test]
fn a_done_chapter_with_a_short_file_becomes_paused() {
    let fixture = shelved();
    let target = done(&fixture, 1);
    write_file(&page(&fixture, &target, "pages/0002.webp"), 7);
    reconciled(&fixture);
    assert_eq!(state_of(&fixture, &target), Some(State::Paused));
}

#[test]
fn a_done_chapter_with_a_file_that_grew_becomes_paused() {
    let fixture = shelved();
    let target = done(&fixture, 1);
    write_file(&page(&fixture, &target, "pages/0001.webp"), 11);
    reconciled(&fixture);
    assert_eq!(state_of(&fixture, &target), Some(State::Paused));
}

#[test]
fn a_done_chapter_with_no_file_is_intact() {
    let fixture = shelved();
    fixture.queue(&[1]);
    fixture.report(1, Event::Started);
    fixture.report(1, Event::Finished);
    reconciled(&fixture);
    assert_eq!(state_of(&fixture, &chapter(1)), Some(State::Done));
}

#[test]
fn a_temporary_file_beside_the_pages_is_not_a_page() {
    let fixture = shelved();
    let target = done(&fixture, 1);
    write_file(&page(&fixture, &target, "pages/0001.webp.part"), 3);
    std::fs::remove_file(page(&fixture, &target, "pages/0001.webp")).expect("remove");
    reconciled(&fixture);
    assert_eq!(state_of(&fixture, &target), Some(State::Paused));
}

#[test]
fn active_records_are_planned_again() {
    let fixture = shelved();
    fixture.queue(&[1, 2]);
    fixture.report(1, Event::Started);
    fixture.report(1, Event::Advanced(Progress::new(1, 3)));
    fixture.report(2, Event::Blocked(Waiting::UnmeteredNetwork));
    let outcome = reconciled(&fixture);
    assert_eq!(
        outcome,
        Reconciled {
            paused: 0,
            planned_again: 2
        }
    );
    assert_eq!(state_of(&fixture, &chapter(1)), Some(State::QUEUED));
    assert_eq!(
        state_of(&fixture, &chapter(2)),
        Some(State::Queued(Queued::Ready))
    );
}

#[test]
fn paused_and_failed_records_stay() {
    let fixture = shelved();
    fixture.queue(&[1, 2]);
    fixture.request(Request::Pause, &Selection::Chapters(vec![chapter(1)]));
    let failure = gatuno_downloads::Failure::TimedOut;
    fixture.report(2, Event::Stopped(failure));
    assert_eq!(reconciled(&fixture), Reconciled::default());
    assert_eq!(state_of(&fixture, &chapter(1)), Some(State::Paused));
    assert_eq!(
        state_of(&fixture, &chapter(2)),
        Some(State::Failed(failure))
    );
}

#[test]
fn the_queue_and_its_order_survive_a_restart_of_the_store() {
    let directory = tempfile::tempdir().expect("directory");
    let sets = [Content::set(), Downloads::set()];
    let first = Arc::new(Database::open(directory.path(), &sets).expect("open"));
    let fixture = common::over(first);
    fixture
        .library
        .shelve(&book(AKIRA), &[chapter(2), chapter(1)]);
    fixture.request(Request::Download, &Selection::Book(book(AKIRA)));
    fixture.library.set_server(Server::Unreachable);
    let (library, pins) = (Arc::clone(&fixture.library), Arc::clone(&fixture.pins));
    drop(fixture.downloads);
    let reopened = Arc::new(Database::open(directory.path(), &sets).expect("reopen"));
    let again = common::built(reopened, (&library, &pins), directory.path());
    let queue = again.queue().expect("queue");
    let order: Vec<_> = queue.into_iter().map(|each| each.chapter).collect();
    assert_eq!(order, vec![chapter(2), chapter(1)]);
}
