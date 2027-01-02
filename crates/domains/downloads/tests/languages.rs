//! A pause of one language of a book (#1044): it pauses what has a record and holds back what
//! was asked to be queued and is not yet, and leaves the other languages alone.

#![cfg(test)]

pub mod common;

use gatuno_downloads::{Request, Selection, State};

use common::{AKIRA, Fixture, book, chapter, run, shelved};

const ENGLISH: &str = "en";
const PORTUGUESE: &str = "pt-BR";

/// Chapters 1 and 3 in English, 2 in Portuguese.
fn in_two_languages() -> Fixture {
    let fixture = shelved();
    fixture.library.speaks(chapter(1), ENGLISH);
    fixture.library.speaks(chapter(2), PORTUGUESE);
    fixture.library.speaks(chapter(3), ENGLISH);
    fixture
}

fn english() -> Selection {
    Selection::Language {
        book: book(AKIRA),
        language: ENGLISH.to_owned(),
    }
}

fn state(fixture: &Fixture, number: u32) -> Option<State> {
    fixture.downloads.state(&chapter(number)).expect("state")
}

#[test]
fn it_pauses_the_chapters_of_the_language_that_have_a_download() {
    let fixture = in_two_languages();
    fixture.queue(&[1, 2]);
    fixture.request(Request::Pause, &english());
    assert_eq!(state(&fixture, 1), Some(State::Paused));
    assert_ne!(state(&fixture, 2), Some(State::Paused));
}

#[test]
fn it_holds_back_the_language_in_a_list_of_the_whole_book_that_is_on_its_way() {
    let fixture = in_two_languages();
    let whole = Selection::Book(book(AKIRA));
    // "Download all" from another screen, whose list has not arrived.
    let listing = fixture.downloads.begin((Request::Download, &whole), None);
    fixture.request(Request::Pause, &english());
    let all = [chapter(1), chapter(2), chapter(3)];
    let queued = fixture.downloads.queue_for((&book(AKIRA), &all), &listing);
    assert_eq!(queued.expect("queued").queued, vec![chapter(2)]);
    assert_eq!(state(&fixture, 1), None);
    // What is asked for after the pause is not held back.
    fixture.queue(&[3]);
    assert!(state(&fixture, 3).is_some());
}

#[test]
fn it_resumes_the_chapters_of_the_language_alone() {
    let fixture = in_two_languages();
    fixture.queue(&[1, 2]);
    let both = Selection::Book(book(AKIRA));
    fixture.request(Request::Pause, &both);
    run(fixture.downloads.apply(Request::Resume, &english())).expect("resumed");
    assert_ne!(state(&fixture, 1), Some(State::Paused));
    assert_eq!(state(&fixture, 2), Some(State::Paused));
}
