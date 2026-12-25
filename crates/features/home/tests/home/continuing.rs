//! `HOME-C8`, `HOME-C20`, `HOME-O1`: continue reading.

use gatuno_home::domain::{CONTINUE_BOOKS, Status, Visibility};
use gatuno_preferences::SensitiveContent;

use super::common::{
    ADA, BOB, Kept, Rig, book_json, named, reads_all, run, safe, serve_details, serve_lists,
    server, settled, titles, until,
};

fn rig_for(uri: &str) -> Rig {
    Rig::over(uri, &Kept::new(SensitiveContent::Shown))
}

/// A server with the two lists, and a device on it.
async fn started() -> (gatuno_testkit::HttpMock, Rig) {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = rig_for(&api.uri());
    (api, rig)
}

#[test]
fn a_guest_has_no_continue_reading_and_nothing_is_read_for_it() {
    run(a_guest_has_none());
}

async fn a_guest_has_none() {
    let (_api, rig) = started().await;
    let state = settled(&rig.home.open()).await;
    assert_eq!(
        (
            state.continue_reading.visibility,
            state.continue_reading.books.len()
        ),
        (Visibility::Hidden, 0)
    );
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
    rig.read(9, 9);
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
    let (api, rig) = started().await;
    rig.sign_in(ADA);
    serve_details(&api, &book_json(7, &[])).await;
    rig.read(7, 7);
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.continue_reading), named(&[7]));
}

#[test]
fn the_sensitive_content_setting_does_not_filter_continue_reading() {
    run(exempt());
}

async fn exempt() {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
    rig.sign_in(ADA);
    serve_details(&api, &book_json(5, &["violence"])).await;
    rig.see(5).await;
    rig.read(5, 5);
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.continue_reading), named(&[5]));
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
