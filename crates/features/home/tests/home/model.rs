//! The state model: what each section and the page say for each outcome of a load.

use gatuno_core::ErrorCode;
use gatuno_home::domain::{HomeBook, Retry, Section, SectionError, State, Status, Visibility};

use super::common::book;

fn card(number: u32) -> HomeBook {
    HomeBook {
        book_id: book(number),
        title: format!("Book {number}"),
        description: None,
        cover: None,
        book_type: None,
        total_chapters: None,
    }
}

fn first() -> State {
    State::first(Section::hidden(None))
}

#[test]
fn a_section_is_hidden_when_empty_and_shown_when_it_has_books() {
    let empty = Section::loading(None).loaded(Vec::new());
    let full = Section::loading(None).loaded(vec![card(1)]);
    assert_eq!(
        (empty.visibility, full.visibility),
        (Visibility::Hidden, Visibility::Shown)
    );
}

#[test]
fn a_failure_keeps_the_books_and_a_section_with_none_stays_hidden() {
    let kept = Section::loading(None)
        .loaded(vec![card(1)])
        .failed(SectionError::Offline);
    let none = Section::loading(None).failed(SectionError::Offline);
    let seen = (
        (kept.visibility, kept.books.len()),
        (none.visibility, none.error),
    );
    let wanted = (
        (Visibility::Shown, 1),
        (Visibility::Hidden, Some(SectionError::Offline)),
    );
    assert_eq!(seen, wanted);
}

#[test]
fn a_load_that_ends_well_clears_the_error() {
    let section = Section::loading(None)
        .failed(SectionError::Failed(ErrorCode::Transient))
        .loaded(vec![card(1)]);
    assert_eq!(section.error, None);
}

#[test]
fn the_page_is_loading_until_both_lists_end() {
    let mut state = first();
    let latest = Section::loading(None).loaded(vec![card(1)]);
    state.put_lists(latest, Section::loading(None));
    assert_eq!(state.status, Status::Loading);
}

#[test]
fn the_page_says_why_it_has_nothing() {
    let outcome = |latest: Section, recent: Section| {
        let mut state = first();
        state.put_lists(latest, recent);
        state.status
    };
    let loading = || Section::loading(None);
    let offline = || loading().failed(SectionError::Offline);
    let broken = || loading().failed(SectionError::Failed(ErrorCode::ServerError));
    let said = [
        outcome(loading().loaded(Vec::new()), loading().loaded(Vec::new())),
        outcome(offline(), offline()),
        outcome(broken(), offline()),
        outcome(loading().loaded(Vec::new()), broken()),
    ];
    let failed = Status::Failed(ErrorCode::ServerError);
    assert_eq!(
        said,
        [Status::Empty, Status::OfflineNothingSaved, failed, failed]
    );
}

#[test]
fn continue_reading_alone_makes_the_page_ready() {
    let mut state = first();
    state.put_lists(
        Section::loading(None).loaded(Vec::new()),
        Section::loading(None).loaded(Vec::new()),
    );
    state.put_continue(Section::loading(None).loaded(vec![card(1)]));
    assert_eq!(state.status, Status::Ready);
}

#[test]
fn featured_is_the_first_five_of_latest_updates_without_its_error() {
    let mut state = first();
    let books: Vec<HomeBook> = (1..=9).map(card).collect();
    let latest = Section::loading(None)
        .loaded(books)
        .failed(SectionError::Offline);
    state.put_lists(latest, Section::loading(None));
    let seen = (state.featured.books.len(), state.featured.error);
    assert_eq!(seen, (5, None));
}

#[test]
fn restarting_the_lists_keeps_continue_reading() {
    let mut state = first();
    state.put_continue(Section::loading(None).loaded(vec![card(1)]));
    state.put_lists(
        Section::loading(None).loaded(vec![card(2)]),
        Section::loading(None),
    );
    state.restart_lists();
    let seen = (
        state.latest_updates.visibility,
        state.continue_reading.books.len(),
    );
    assert_eq!(seen, (Visibility::Loading, 1));
}

#[test]
fn the_page_stays_loading_while_continue_reading_may_still_fill_it() {
    let mut state = State::first(Section::loading(None));
    state.put_lists(
        Section::loading(None).failed(SectionError::Offline),
        Section::loading(None).failed(SectionError::Offline),
    );
    let before = state.status;
    state.put_continue(Section::loading(None).loaded(vec![card(1)]));
    assert_eq!((before, state.status), (Status::Loading, Status::Ready));
}

#[test]
fn a_section_is_retried_only_while_it_says_an_error() {
    let kept = || Section::loading(None).loaded(vec![card(1)]);
    let mut fine = kept();
    let mut broken = kept().failed(SectionError::Offline);
    let changed = (fine.retried(), broken.retried(), broken.retried());
    assert_eq!(changed, (false, true, false));
    assert_eq!((fine.retry, broken.retry), (Retry::Idle, Retry::Running));
    assert_eq!(broken.error, Some(SectionError::Offline), "until it ends");
    let ended = (
        broken.clone().failed(SectionError::Offline).retry,
        broken.loaded(vec![card(1)]).retry,
    );
    assert_eq!(ended, (Retry::Idle, Retry::Idle));
}

#[test]
fn retrying_the_lists_marks_the_one_that_failed_and_not_featured() {
    let mut state = first();
    state.put_lists(
        Section::loading(None)
            .loaded(vec![card(1)])
            .failed(SectionError::Offline),
        Section::loading(None).loaded(vec![card(2)]),
    );
    assert!(state.retry_lists(), "the state changed");
    let seen = [
        &state.latest_updates,
        &state.recently_added,
        &state.featured,
    ]
    .map(|section| section.retry);
    assert_eq!(seen, [Retry::Running, Retry::Idle, Retry::Idle]);
}

#[test]
fn a_book_the_server_sends_twice_is_kept_once_in_its_first_place() {
    let section = Section::loading(None).loaded(vec![card(2), card(1), card(2)]);
    let titles: Vec<&str> = section
        .books
        .iter()
        .map(|each| each.title.as_str())
        .collect();
    assert_eq!(titles, ["Book 2", "Book 1"]);
}

#[test]
fn saved_books_stand_in_for_the_skeletons_only() {
    let saved = || vec![card(1)];
    let first = Section::loading(None).meanwhile(saved());
    let none = Section::loading(None).meanwhile(Vec::new());
    let later = Section::loading(None)
        .loaded(vec![card(2), card(3)])
        .meanwhile(saved());
    let seen = [first, none, later].map(|each| (each.visibility, each.books.len()));
    let wanted = [
        (Visibility::Shown, 1),
        (Visibility::Loading, 0),
        (Visibility::Shown, 2),
    ];
    assert_eq!(seen, wanted);
}

#[test]
fn a_server_found_away_excuses_continue_reading_too() {
    let mut state = first();
    let late = SectionError::Failed(ErrorCode::Transient);
    state.put_continue(Section::loading(None).loaded(vec![card(1)]).failed(late));
    assert!(state.go_offline(), "the state changed");
    let section = &state.continue_reading;
    assert_eq!((section.error, section.books.len()), (None, 1));
}
