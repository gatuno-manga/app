//! `HOME-C8`, `HOME-C20`, `HOME-C22`, `HOME-O1`: continue reading.

use std::time::Duration;

use gatuno_core::ErrorCode;
use gatuno_home::domain::{CONTINUE_BOOKS, Section, SectionError, State, Status, Visibility};
use gatuno_preferences::SensitiveContent;
use gatuno_testkit::HttpMock;

use super::common::{
    ADA, BOB, Kept, Rig, book, book_json, fail_by_ids, named, reads_all, row_requests, run, safe,
    serve_by_ids, serve_by_ids_after, serve_details, serve_lists, server, settled, titles, until,
};
use super::scripted::quiet;

fn rig_for(uri: &str) -> Rig {
    Rig::over(uri, &Kept::new(SensitiveContent::Shown))
}

/// A server with the two lists and the books 1 to 12, and a device on it.
async fn started() -> (HttpMock, Rig) {
    let (api, rig) = lists_only().await;
    serve_by_ids(&api, &newest_first(1, 12)).await;
    (api, rig)
}

/// As [`started`], with no answer to the request by ids yet.
async fn lists_only() -> (HttpMock, Rig) {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = rig_for(&api.uri());
    (api, rig)
}

/// The books the server has, as it orders them: by creation date.
fn newest_first(first: u32, last: u32) -> Vec<serde_json::Value> {
    safe(first, last).into_iter().rev().collect()
}

#[test]
fn a_guest_continues_what_this_device_read() {
    run(a_guest_reads());
}

async fn a_guest_reads() {
    let (api, rig) = started().await;
    let nothing = settled(&rig.home.open()).await.continue_reading.visibility;
    reads_all(&rig, &api, &[3, 1]).await;
    let read = |state: &State| !state.continue_reading.books.is_empty();
    let state = until(&rig.home.open(), read).await;
    assert_eq!(
        (
            nothing,
            state.continue_reading.visibility,
            titles(&state.continue_reading)
        ),
        (Visibility::Hidden, Visibility::Shown, named(&[1, 3]))
    );
}

#[test]
fn a_book_read_while_the_home_is_open_comes_into_the_row() {
    run(read_while_open());
}

fn only_book_3(state: &State) -> bool {
    titles(&state.continue_reading) == named(&[3])
}

fn book_1_before_book_3(state: &State) -> bool {
    titles(&state.continue_reading) == named(&[1, 3])
}

/// A home left open while books 3 and then 1 are read over it.
async fn open_while_reading() -> (HttpMock, Rig, gatuno_home::Screen) {
    let (api, rig) = started().await;
    let screen = rig.home.open();
    settled(&screen).await;
    reads_all(&rig, &api, &[3]).await;
    until(&screen, only_book_3).await;
    reads_all(&rig, &api, &[1]).await;
    (api, rig, screen)
}

/// The same screen, with no reload: what the reader does over the home.
async fn read_while_open() {
    let (api, rig, screen) = open_while_reading().await;
    until(&screen, book_1_before_book_3).await;
    quiet().await;
    let asked = row_requests(&api).await.len();
    // The same book again: the row holds the same books, so nothing is asked.
    rig.read(1, 20);
    quiet().await;
    assert_eq!(row_requests(&api).await.len(), asked);
}

/// Book 3 was read and the home is loading its row; book 1 is read meanwhile.
async fn read_during_the_load() -> (HttpMock, Rig, gatuno_home::Screen) {
    let (api, rig) = lists_only().await;
    serve_by_ids_after(&api, &newest_first(1, 12), DELAY).await;
    rig.reads(&api, 3).await;
    serve_details(&api, &book_json(1, &[])).await;
    rig.see(1).await;
    let screen = rig.home.open();
    asked_once(&api).await;
    rig.read(1, 1);
    (api, rig, screen)
}

#[test]
fn a_book_read_while_the_row_loads_comes_into_it() {
    run(async {
        let (_api, _rig, screen) = read_during_the_load().await;

        let state = until(&screen, book_1_before_book_3).await;

        assert_eq!(state.continue_reading.visibility, Visibility::Shown);
    });
}

#[test]
fn a_signed_in_user_continues_the_most_recent_books_first() {
    run(the_most_recent_first());
}

async fn the_most_recent_first() {
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    reads_all(&rig, &api, &[3, 1, 2]).await;
    let screen = rig.home.open();
    let first = screen.state().continue_reading.visibility;
    let state = settled(&screen).await;
    let shown = (
        state.continue_reading.visibility,
        titles(&state.continue_reading),
    );
    assert_eq!(
        (first, shown),
        (Visibility::Loading, (Visibility::Shown, named(&[2, 1, 3])))
    );
}

#[test]
fn continue_reading_holds_at_most_ten_books() {
    run(at_most_ten());
}

async fn at_most_ten() {
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    reads_all(&rig, &api, &(1..=12).collect::<Vec<u32>>()).await;
    let state = settled(&rig.home.open()).await;
    let books = titles(&state.continue_reading);
    assert_eq!(
        (books.len(), books.first().cloned()),
        (CONTINUE_BOOKS, Some("Book 12".into()))
    );
}

#[test]
fn a_book_the_server_does_not_have_is_left_out_without_hiding_the_section() {
    run(left_out());
}

async fn left_out() {
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    rig.reads(&api, 1).await;
    rig.read(99, 99);
    let state = settled(&rig.home.open()).await;
    let section = state.continue_reading;
    assert_eq!(
        (titles(&section), section.visibility, section.error),
        (named(&[1]), Visibility::Shown, None)
    );
}

#[test]
fn a_book_that_is_not_saved_is_fetched_when_the_server_answers() {
    run(fetched());
}

async fn fetched() {
    let (_api, rig) = started().await;
    rig.sign_in(ADA);
    rig.read(7, 7);
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.continue_reading), named(&[7]));
}

#[test]
fn the_sensitive_content_setting_does_not_filter_continue_reading() {
    run(exempt());
}

/// A device that hides sensitive content, whose user reads two violent books and has seen one.
async fn violent_reads() -> (HttpMock, Rig) {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
    rig.sign_in(ADA);
    serve_details(&api, &book_json(5, &["violence"])).await;
    rig.see(5).await;
    rig.read(5, 5);
    rig.read(7, 7);
    (api, rig)
}

async fn exempt() {
    let (api, rig) = violent_reads().await;
    let violent = [7, 5].map(|number| book_json(number, &["violence"]));
    serve_by_ids(&api, &violent).await;
    let screen = rig.home.open();
    let both = |state: &State| state.continue_reading.books.len() == 2;
    let state = until(&screen, both).await;
    assert_eq!(told(&state.continue_reading), (named(&[7, 5]), None));
}

#[test]
fn it_loads_when_the_user_signs_in_and_is_hidden_again_when_the_user_signs_out() {
    run(signs_in_and_out());
}

async fn signs_in_and_out() {
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    rig.reads(&api, 1).await;
    rig.sign_out();
    let screen = rig.home.open();
    let guest = settled(&screen).await.continue_reading.visibility;
    rig.sign_in(ADA);
    let user = until(&screen, |state| !state.continue_reading.books.is_empty()).await;
    rig.sign_out();
    let after = until(&screen, |state| state.continue_reading.books.is_empty()).await;
    let seen = (
        guest,
        titles(&user.continue_reading),
        after.continue_reading.visibility,
    );
    assert_eq!(seen, (Visibility::Hidden, named(&[1]), Visibility::Hidden));
}

#[test]
fn another_user_never_sees_the_books_of_the_one_before() {
    run(another_user());
}

async fn another_user() {
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    rig.reads(&api, 1).await;
    rig.sign_in(BOB);
    rig.reads(&api, 2).await;
    rig.sign_in(ADA);
    let screen = rig.home.open();
    let first = titles(&settled(&screen).await.continue_reading);
    rig.sign_in(BOB);
    let second = until(&screen, is_bob_and_ready).await;
    assert_eq!((first, second.status), (named(&[1]), Status::Ready));
}

fn is_bob_and_ready(state: &gatuno_home::domain::State) -> bool {
    titles(&state.continue_reading) == named(&[2]) && state.status == Status::Ready
}

fn ids(numbers: &[u32]) -> Vec<String> {
    let text = |number: &u32| book(*number).as_str().to_owned();
    numbers.iter().map(text).collect()
}

/// The books continue reading has and why its last load failed.
fn told(section: &Section) -> (Vec<String>, Option<SectionError>) {
    (titles(section), section.error)
}

#[test]
fn ten_books_that_are_not_saved_are_one_request_and_keep_the_order_of_the_progress() {
    run(one_request());
}

/// Ten books the user has read and the device has never seen, in the order they were read.
const READ: [u32; 10] = [24, 29, 21, 27, 30, 23, 28, 22, 26, 25];

async fn ten_reads() -> (HttpMock, Rig) {
    let (api, rig) = lists_only().await;
    serve_by_ids(&api, &newest_first(21, 30)).await;
    rig.sign_in(ADA);
    for number in READ {
        rig.read(number, number);
    }
    (api, rig)
}

async fn one_request() {
    let (api, rig) = ten_reads().await;
    let state = settled(&rig.home.open()).await;
    let recent: Vec<u32> = READ.into_iter().rev().collect();
    assert_eq!(told(&state.continue_reading), (named(&recent), None));
    let all = api.requests_without_probe().await.len();
    let row = row_requests(&api).await;
    assert_eq!((all, row), (3, vec![ids(&recent)]), "the lists and the row");
}

#[test]
fn saved_books_are_asked_for_too_in_one_request() {
    run(saved_too());
}

async fn saved_too() {
    let (api, rig) = lists_only().await;
    rig.sign_in(ADA);
    reads_all(&rig, &api, &[1, 2]).await;
    rig.read(7, 7);
    let mut renamed = book_json(1, &[]);
    renamed["title"] = "A new title".into();
    serve_by_ids(&api, &[book_json(7, &[]), book_json(2, &[]), renamed]).await;
    let screen = rig.home.open();
    let state = until(&screen, |state| state.continue_reading.books.len() == 3).await;
    let shown = titles(&state.continue_reading);
    assert_eq!(shown, ["Book 7", "Book 2", "A new title"]);
    assert_eq!(row_requests(&api).await, [ids(&[7, 2, 1])]);
}

#[test]
fn with_no_recent_book_nothing_is_asked() {
    run(nothing_to_ask());
}

async fn nothing_to_ask() {
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    let state = settled(&rig.home.open()).await;
    let section = &state.continue_reading;
    assert_eq!(
        (section.visibility, section.error),
        (Visibility::Hidden, None)
    );
    assert_eq!(row_requests(&api).await.len(), 0);
}

/// ADA reads the books 1 and 7. The device has the first; the lists of the server have no 7.
async fn one_of_two_saved() -> (HttpMock, Rig) {
    let (api, rig) = lists_only().await;
    rig.sign_in(ADA);
    rig.reads(&api, 1).await;
    rig.read(7, 7);
    (api, rig)
}

#[test]
fn the_saved_books_show_while_the_request_runs() {
    run(saved_first());
}

async fn saved_first() {
    let (api, rig) = one_of_two_saved().await;
    serve_by_ids_after(&api, &newest_first(1, 7), Duration::from_secs(1)).await;
    let screen = rig.home.open();
    let has_books = |state: &State| !state.continue_reading.books.is_empty();
    let first = until(&screen, has_books).await;
    assert_eq!(told(&first.continue_reading), (named(&[1]), None));
    let both = |state: &State| state.continue_reading.books.len() == 2;
    let after = until(&screen, both).await;
    assert_eq!(told(&after.continue_reading), (named(&[7, 1]), None));
}

#[test]
fn a_request_that_fails_keeps_the_saved_books_and_says_why() {
    run(failing(500, ErrorCode::ServerError));
    run(failing(429, ErrorCode::TooManyRequests));
}

fn in_error(state: &State) -> bool {
    state.continue_reading.error.is_some()
}

async fn failing(status: u16, code: ErrorCode) {
    let (api, rig) = one_of_two_saved().await;
    fail_by_ids(&api, status).await;
    let state = until(&rig.home.open(), in_error).await;
    let failed = Some(SectionError::Failed(code));
    assert_eq!(told(&state.continue_reading), (named(&[1]), failed));
}

#[test]
fn a_request_that_fails_with_nothing_saved_is_an_error_and_not_an_empty_row() {
    run(failing_bare());
}

async fn failing_bare() {
    let (api, rig) = lists_only().await;
    rig.sign_in(ADA);
    rig.read(7, 7);
    fail_by_ids(&api, 500).await;
    let state = until(&rig.home.open(), in_error).await;
    let section = &state.continue_reading;
    let failed = Some(SectionError::Failed(ErrorCode::ServerError));
    assert_eq!(told(section), (Vec::new(), failed));
    assert_eq!(section.visibility, Visibility::Hidden);
}

#[test]
fn a_failed_refresh_has_the_book_read_since_in_its_place() {
    run(read_since());
}

async fn read_since() {
    let (api, rig) = lists_only().await;
    rig.sign_in(ADA);
    reads_all(&rig, &api, &[2, 1]).await;
    fail_by_ids(&api, 500).await;
    let screen = rig.home.open();
    let first = until(&screen, in_error).await;
    rig.read(2, 3);
    screen.reload();
    let moved = |state: &State| state.continue_reading.books != first.continue_reading.books;
    let after = until(&screen, moved).await;
    let orders = [&first, &after].map(|state| titles(&state.continue_reading));
    assert_eq!(orders, [named(&[1, 2]), named(&[2, 1])]);
    assert!(in_error(&after));
}

#[test]
fn a_saved_book_the_server_leaves_out_stays() {
    run(saved_and_hidden());
}

async fn saved_and_hidden() {
    let (api, rig) = one_of_two_saved().await;
    // Read again since, so it comes before the book of the answer.
    rig.read(1, 9);
    serve_by_ids(&api, &[book_json(7, &[])]).await;
    let screen = rig.home.open();
    let both = |state: &State| state.continue_reading.books.len() == 2;
    let state = until(&screen, both).await;
    assert_eq!(told(&state.continue_reading), (named(&[1, 7]), None));
}

#[test]
fn a_server_that_is_there_and_does_not_answer_in_time_is_said_and_asked_once() {
    run(slow());
}

async fn slow() {
    let (api, rig) = one_of_two_saved().await;
    serve_by_ids_after(&api, &newest_first(1, 7), Duration::from_secs(5)).await;
    let state = until(&rig.home.open(), in_error).await;
    let late = Some(SectionError::Failed(ErrorCode::Transient));
    assert_eq!(told(&state.continue_reading), (named(&[1]), late));
    quiet().await;
    assert_eq!(row_requests(&api).await.len(), 1);
}

#[test]
fn a_request_of_the_user_before_is_dropped() {
    run(another_user_meanwhile());
}

async fn asked_once(api: &HttpMock) {
    while row_requests(api).await.is_empty() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// How long the server takes for the books of the row.
const DELAY: Duration = Duration::from_millis(500);

/// BOB reads the book 8 and ADA, who is signed in, the book 7.
async fn two_readers() -> (HttpMock, Rig) {
    let (api, rig) = lists_only().await;
    serve_by_ids_after(&api, &newest_first(7, 8), DELAY).await;
    rig.sign_in(BOB);
    rig.read(8, 8);
    rig.sign_in(ADA);
    rig.read(7, 7);
    (api, rig)
}

async fn another_user_meanwhile() {
    let (api, rig) = two_readers().await;
    let screen = rig.home.open();
    asked_once(&api).await;
    rig.sign_in(BOB);
    let has_books = |state: &State| !state.continue_reading.books.is_empty();
    let first = until(&screen, has_books).await;
    tokio::time::sleep(DELAY).await;
    let seen = [first, screen.state()].map(|state| titles(&state.continue_reading));
    assert_eq!(seen, [named(&[8]), named(&[8])]);
    not_stored(&rig);
}

/// The book of the dropped answer is stored for neither of the two.
fn not_stored(rig: &Rig) {
    let of_bob = rig.content.book(&book(7));
    rig.sign_in(ADA);
    let of_ada = rig.content.book(&book(7));
    assert_eq!([of_bob, of_ada], [Ok(None), Ok(None)]);
}
