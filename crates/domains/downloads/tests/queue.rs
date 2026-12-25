//! The queue over the store: one chapter, a selection and a whole book, the engine's events,
//! the cover pin, and the files of a record.

#![cfg(test)]

pub mod common;

use gatuno_downloads::{
    ByteCount, DownloadError, Event, Finished, Progress, Refused, Request, Selection, State,
};

use common::{AKIRA, Fixture, Server, book, chapter, name, run, shelved};

fn apply(fixture: &Fixture, asked: Request, selection: &Selection) -> Result<u32, DownloadError> {
    let done = run(fixture.downloads.apply(asked, selection));
    done.map(|applied| applied.changed)
}

fn one(number: u32) -> Selection {
    Selection::Chapters(vec![chapter(number)])
}

fn state(fixture: &Fixture, number: u32) -> Option<State> {
    fixture.downloads.state(&chapter(number)).expect("state")
}

/// Applies `asked` to chapter 1 and answers the state it is in after.
fn then(fixture: &Fixture, asked: Request) -> Option<State> {
    apply(fixture, asked, &one(1)).expect("request");
    state(fixture, 1)
}

#[test]
fn a_chapter_is_downloaded_paused_resumed_and_deleted() {
    let fixture = shelved();
    assert_eq!(then(&fixture, Request::Download), Some(State::QUEUED));
    assert_eq!(then(&fixture, Request::Pause), Some(State::Paused));
    assert_eq!(then(&fixture, Request::Resume), Some(State::QUEUED));
    assert_eq!(then(&fixture, Request::Delete), None);
}

#[test]
fn a_request_that_does_not_fit_changes_nothing() {
    let fixture = shelved();
    assert_eq!(apply(&fixture, Request::Resume, &one(1)), Ok(0));
    assert_eq!(apply(&fixture, Request::Download, &one(1)), Ok(1));
    assert_eq!(apply(&fixture, Request::Download, &one(1)), Ok(0));
    assert_eq!(apply(&fixture, Request::Retry, &one(1)), Ok(0));
}

#[test]
fn a_failed_chapter_is_retried() {
    let fixture = shelved();
    apply(&fixture, Request::Download, &one(1)).expect("queued");
    let failure = gatuno_downloads::Failure::NotFound;
    fixture
        .downloads
        .report(&chapter(1), Event::Stopped(failure))
        .expect("failed");
    assert_eq!(state(&fixture, 1), Some(State::Failed(failure)));
    assert_eq!(apply(&fixture, Request::Retry, &one(1)), Ok(1));
    assert_eq!(state(&fixture, 1), Some(State::QUEUED));
}

#[test]
fn a_selection_applies_to_the_chapters_it_fits() {
    let fixture = shelved();
    let both = Selection::Chapters(vec![chapter(1), chapter(2)]);
    assert_eq!(apply(&fixture, Request::Download, &both), Ok(2));
    apply(&fixture, Request::Pause, &one(1)).expect("paused");
    assert_eq!(apply(&fixture, Request::Pause, &both), Ok(1));
    assert_eq!(apply(&fixture, Request::Resume, &both), Ok(2));
    assert_eq!(apply(&fixture, Request::Delete, &both), Ok(2));
}

#[test]
fn download_all_queues_every_chapter_across_the_pages_of_the_list() {
    let fixture = shelved();
    let whole = Selection::Book(book(AKIRA));
    assert_eq!(apply(&fixture, Request::Download, &whole), Ok(3));
    let queued: Vec<_> = fixture.downloads.queue().expect("queue");
    let order: Vec<_> = queued.iter().map(|record| record.chapter.clone()).collect();
    assert_eq!(order, vec![chapter(1), chapter(2), chapter(3)]);
    assert_eq!(apply(&fixture, Request::Download, &whole), Ok(0));
}

#[test]
fn a_whole_book_needs_the_server_and_queues_nothing_without_it() {
    let fixture = shelved();
    fixture.library.set_server(Server::Unreachable);
    let whole = Selection::Book(book(AKIRA));
    assert_eq!(
        apply(&fixture, Request::Download, &whole),
        Err(DownloadError::NeedsConnection)
    );
    assert!(fixture.downloads.queue().expect("queue").is_empty());
}

#[test]
fn a_request_on_a_whole_book_reaches_the_chapters_that_have_a_record() {
    let fixture = shelved();
    let whole = Selection::Book(book(AKIRA));
    apply(&fixture, Request::Download, &whole).expect("queued");
    fixture.library.set_server(Server::Unreachable);
    assert_eq!(apply(&fixture, Request::Pause, &whole), Ok(3));
    assert_eq!(apply(&fixture, Request::Resume, &whole), Ok(3));
    assert_eq!(apply(&fixture, Request::Delete, &whole), Ok(3));
    assert!(fixture.downloads.queue().expect("queue").is_empty());
}

#[test]
fn a_chapter_the_device_never_saw_is_unknown() {
    let fixture = shelved();
    let result = apply(&fixture, Request::Download, &one(9));
    assert_eq!(result, Err(DownloadError::UnknownChapter));
    assert_eq!(state(&fixture, 9), None);
}

#[test]
fn the_cover_is_pinned_with_the_first_download_of_a_book_and_released_with_the_last() {
    let fixture = shelved();
    let both = Selection::Chapters(vec![chapter(1), chapter(2)]);
    apply(&fixture, Request::Download, &both).expect("queued");
    assert_eq!(
        fixture.pins.held(),
        vec![(AKIRA.to_owned(), "download:guest".to_owned())]
    );
    apply(&fixture, Request::Delete, &one(1)).expect("deleted");
    assert_eq!(fixture.pins.held().len(), 1);
    apply(&fixture, Request::Delete, &one(2)).expect("deleted");
    assert!(fixture.pins.held().is_empty());
}

#[test]
fn the_engine_moves_a_chapter_through_its_events() {
    let fixture = shelved();
    apply(&fixture, Request::Download, &one(1)).expect("queued");
    let moved = |happened| fixture.downloads.report(&chapter(1), happened);
    assert_eq!(moved(Event::Started), Ok(State::Running(Progress::EMPTY)));
    let half = Progress::new(1, 2);
    assert_eq!(moved(Event::Advanced(half)), Ok(State::Running(half)));
    assert_eq!(moved(Event::Finished), Ok(State::Done));
    assert!(matches!(
        moved(Event::Started),
        Err(DownloadError::Refused(Refused::Illegal { .. }))
    ));
}

#[test]
fn an_event_for_a_chapter_with_no_download_is_refused() {
    let fixture = shelved();
    let result = fixture.downloads.report(&chapter(1), Event::Started);
    assert_eq!(result, Err(DownloadError::NoDownload));
}

#[test]
fn a_chapter_is_done_only_when_every_file_has_its_length() {
    let fixture = shelved();
    fixture.queue(&[1]);
    let names = vec![name("pages/0001.webp"), name("pages/0002.webp")];
    fixture.downloads.plan(&chapter(1), names).expect("plan");
    fixture.report(1, Event::Started);
    let finish = || fixture.downloads.report(&chapter(1), Event::Finished);
    let refused = Err(DownloadError::Refused(Refused::FilesIncomplete));
    assert_eq!(finish(), refused);
    fixture.finish(&chapter(1), ("pages/0001.webp", 10));
    assert_eq!(finish(), refused);
    fixture.finish(&chapter(1), ("pages/0002.webp", 20));
    assert_eq!(finish(), Ok(State::Done));
}

#[test]
fn a_file_the_chapter_does_not_list_has_no_length_to_store() {
    let fixture = shelved();
    fixture.queue(&[1]);
    let finished = Finished {
        name: name("a.pdf"),
        length: ByteCount::new(1),
    };
    let result = fixture.downloads.complete(&chapter(1), &finished);
    assert_eq!(result, Err(DownloadError::UnknownFile));
}

#[test]
fn planning_again_keeps_the_length_of_a_file_that_is_still_listed() {
    let fixture = shelved();
    fixture.queue(&[1]);
    fixture.store_files(1, &[("pages/0001.webp", 10)]);
    let names = vec![name("pages/0001.webp"), name("pages/0003.webp")];
    fixture.downloads.plan(&chapter(1), names).expect("plan");
    let record = fixture.downloads.record(&chapter(1)).expect("record");
    let files = record.expect("some").files;
    let lengths: Vec<_> = files.iter().map(|file| file.length).collect();
    assert_eq!(lengths, vec![Some(ByteCount::new(10)), None]);
}

#[test]
fn a_plan_that_lists_a_name_twice_is_refused() {
    let fixture = shelved();
    fixture.queue(&[1]);
    let names = vec![name("a.pdf"), name("a.pdf")];
    let result = fixture.downloads.plan(&chapter(1), names);
    assert_eq!(result, Err(DownloadError::DuplicateFile));
}
