//! `HOME-O1`, `HOME-O2`, `HOME-C12`, `HOME-O4`: offline, Retry and the reload on reconnect.

use std::time::Duration;

use gatuno_core::ErrorCode;
use gatuno_home::application::Screen;
use gatuno_home::domain::{SectionError, State, Status, Visibility};
use gatuno_http::Reachability;
use gatuno_preferences::SensitiveContent;
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, RefusedPort, SilentPort};

use super::common::{
    ADA, Kept, Rig, book_json, list_requests, mount, named, numbered, row_requests, run, safe,
    serve_by_ids, serve_details, serve_lists, server, settled, titles, until,
};

/// A device that has seen the lists, restarted with a server that does not answer.
async fn restarted_offline() -> (Rig, Kept, RefusedPort) {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(1, 3)).await;
    let kept = Kept::new(SensitiveContent::Shown);
    let first = Rig::over(&api.uri(), &kept);
    settled(&first.home.open()).await;
    let port = RefusedPort::bind().expect("port");
    let rig = Rig::over(&port.uri(), &kept);
    (rig, kept, port)
}

#[test]
fn offline_the_lists_hold_the_saved_books_and_say_nothing_is_wrong() {
    run(offline_the_lists_hold_the_saved_books_and_say_nothing_is_wrong_case());
}

async fn offline_the_lists_hold_the_saved_books_and_say_nothing_is_wrong_case() {
    let (rig, _, _port) = restarted_offline().await;
    let state = settled(&rig.home.open()).await;
    let mut latest = titles(&state.latest_updates);
    latest.sort();
    assert_eq!(latest, numbered(1, 3));
    assert_eq!(state.latest_updates.error, None);
    assert_eq!(state.status, Status::Ready);
}

#[test]
fn a_continue_reading_book_that_is_not_saved_is_left_out_offline() {
    run(a_continue_reading_book_that_is_not_saved_is_left_out_offline_case());
}

/// ADA reads the books 1 and 8 and the device has the first; then it starts with no server.
async fn reading_offline() -> (Rig, RefusedPort) {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(1, 3)).await;
    let kept = Kept::new(SensitiveContent::Shown);
    let online = Rig::over(&api.uri(), &kept);
    online.sign_in(ADA);
    serve_details(&api, &book_json(1, &[])).await;
    online.see(1).await;
    online.read(1, 1);
    online.read(8, 8);
    let port = RefusedPort::bind().expect("port");
    let rig = Rig::over(&port.uri(), &kept);
    rig.sign_in(ADA);
    (rig, port)
}

async fn a_continue_reading_book_that_is_not_saved_is_left_out_offline_case() {
    let (rig, port) = reading_offline().await;
    let state = settled(&rig.home.open()).await;
    let section = &state.continue_reading;
    assert_eq!((titles(section), section.error), (named(&[1]), None));
    assert_eq!(section.visibility, Visibility::Shown);
    comes_back(&rig, port).await;
}

/// The server answers again: the row is asked for once and is whole.
async fn comes_back(rig: &Rig, port: RefusedPort) {
    let screen = rig.home.open();
    settled(&screen).await;
    rig.http.set_reachability(Reachability::Unreachable);
    let back = server_back(port).await;
    serve_by_ids(&back, &[book_json(8, &[]), book_json(1, &[])]).await;
    rig.http.set_reachability(Reachability::Reachable);
    let whole = |state: &State| state.continue_reading.books.len() == 2;
    let state = until(&screen, whole).await;
    assert_eq!(titles(&state.continue_reading), named(&[8, 1]));
    assert_eq!(row_requests(&back).await.len(), 1);
}

/// A fresh device whose server does not answer, and the port it will answer on.
fn nothing_saved() -> (Rig, RefusedPort) {
    let port = RefusedPort::bind().expect("port");
    let rig = Rig::over(&port.uri(), &Kept::new(SensitiveContent::Shown));
    (rig, port)
}

#[test]
fn nothing_saved_and_no_server_is_the_offline_status() {
    run(nothing_saved_and_no_server_is_the_offline_status_case());
}

async fn nothing_saved_and_no_server_is_the_offline_status_case() {
    let (rig, _port) = nothing_saved();
    let state = settled(&rig.home.open()).await;
    assert_eq!(state.status, Status::OfflineNothingSaved);
    assert_eq!(state.latest_updates.error, Some(SectionError::Offline));
    assert_eq!(state.recently_added.error, Some(SectionError::Offline));
    assert_eq!(state.latest_updates.visibility, Visibility::Hidden);
}

#[test]
fn retry_while_the_server_does_not_answer_keeps_the_offline_status() {
    run(retry_while_the_server_does_not_answer_keeps_the_offline_status_case());
}

async fn retry_while_the_server_does_not_answer_keeps_the_offline_status_case() {
    let (rig, _port) = nothing_saved();
    let screen = rig.home.open();
    settled(&screen).await;
    screen.retry();
    let state = settled(&screen).await;
    assert_eq!(state.status, Status::OfflineNothingSaved);
}

/// The server at the address the client holds, started after the client was built.
async fn server_back(port: RefusedPort) -> HttpMock {
    let back = HttpMock::start_on(port).await.expect("the port listens");
    serve_lists(&back, &safe(1, 3), &safe(4, 6)).await;
    back
}

#[test]
fn retry_loads_the_home_once_the_server_answers() {
    run(retry_loads_the_home_once_the_server_answers_case());
}

async fn retry_loads_the_home_once_the_server_answers_case() {
    let (rig, port) = nothing_saved();
    let screen = rig.home.open();
    settled(&screen).await;
    let back = server_back(port).await;
    screen.retry();
    let state = until(&screen, |state| state.status == Status::Ready).await;
    assert_eq!(titles(&state.latest_updates), numbered(1, 3));
    assert_eq!(titles(&state.recently_added), numbered(4, 6));
    assert!(list_requests(&back).await >= 2);
}

#[test]
fn the_home_reloads_once_on_its_own_when_the_server_is_reachable_again() {
    run(the_home_reloads_once_on_its_own_when_the_server_is_reachable_again_case());
}

async fn the_home_reloads_once_on_its_own_when_the_server_is_reachable_again_case() {
    let (rig, port) = nothing_saved();
    let screen = rig.home.open();
    settled(&screen).await;
    rig.http.set_reachability(Reachability::Unreachable);
    let back = server_back(port).await;
    assert_eq!(list_requests(&back).await, 0, "nothing asked it yet");
    rig.http.set_reachability(Reachability::Reachable);
    until(&screen, |state| state.status == Status::Ready).await;
    assert_eq!(list_requests(&back).await, 2, "one read per list, no more");
}

#[test]
fn a_slow_list_of_a_healthy_server_is_asked_for_once() {
    run(a_slow_list_of_a_healthy_server_is_asked_for_once_case());
}

/// Fails when the reachability changes in 3 seconds, longer than the stable period after which
/// the value came back before #814.
async fn stays_reachable(rig: &Rig) {
    let mut reach = rig.http.reachability();
    let changed = tokio::time::timeout(Duration::from_secs(3), reach.changed()).await;
    assert!(changed.is_err(), "the value changed: {changed:?}");
    assert_eq!(reach.current(), Reachability::Reachable);
}

/// Before #814 the timeout flipped the reachability, the probe flipped it back 2 s later and the
/// open home asked again, every 5 s.
async fn a_slow_list_of_a_healthy_server_is_asked_for_once_case() {
    let api = server().await;
    let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(4));
    mount(&api, "/books", slow).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    let screen = rig.home.open();
    let state = settled(&screen).await;
    let timed_out = Some(SectionError::Failed(ErrorCode::Transient));
    let errors = [state.latest_updates.error, state.recently_added.error];
    assert_eq!(errors, [timed_out, timed_out]);
    stays_reachable(&rig).await;
    assert_eq!(list_requests(&api).await, 2, "one read per list, no more");
}

#[test]
fn a_slow_list_of_a_healthy_server_shows_the_saved_books_with_retry_and_is_asked_for_once() {
    run(slow_with_saved_books_case());
}

/// A healthy server whose lists take longer than a request waits.
async fn slow_lists() -> HttpMock {
    let api = server().await;
    let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(4));
    mount(&api, "/books", slow).await;
    api
}

async fn slow_with_saved_books_case() {
    let (_, kept, _port) = restarted_offline().await;
    let api = slow_lists().await;
    let rig = Rig::over(&api.uri(), &kept);
    let screen = rig.home.open();
    let state = settled(&screen).await;
    let latest = &state.latest_updates;
    let slow = Some(SectionError::Failed(ErrorCode::Transient));
    assert_eq!((latest.books.len(), latest.error), (3, slow));
    stays_reachable(&rig).await;
    assert_eq!(list_requests(&api).await, 2, "one read per list, no more");
}

/// A home server left behind: the packets are dropped, and later the device is back.
#[test]
fn a_silent_server_shows_the_saved_home_and_the_home_reloads_once_when_it_is_back() {
    run(silent_server_case());
}

async fn silent_server_case() {
    let (_, kept, port) = restarted_offline().await;
    let port = SilentPort::deaf(port).expect("silent");
    let rig = Rig::over(&port.uri(), &kept);
    let screen = rig.home.open();
    // The check of the server ends at about the same time as the first read.
    let offline =
        |state: &State| state.status == Status::Ready && state.latest_updates.error.is_none();
    until(&screen, offline).await;
    let back = server_back(port.release().expect("port")).await;
    let fresh = |state: &State| titles(&state.recently_added) == numbered(4, 6);
    until(&screen, fresh).await;
    assert_eq!(list_requests(&back).await, 2, "one read per list");
}

/// The device saw the lists; then the server refuses every list request (#973).
async fn throttled_lists() -> State {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let kept = Kept::new(SensitiveContent::Shown);
    let first = Rig::over(&api.uri(), &kept);
    settled(&first.home.open()).await;
    api.reset().await.expect("reset");
    let refusal = ResponseTemplate::new(429).insert_header("Retry-After", "60");
    mount(&api, "/books", refusal).await;
    let rig = Rig::over(&api.uri(), &kept);
    settled(&rig.home.open()).await
}

async fn throttled_lists_case() {
    let state = throttled_lists().await;
    let section = &state.latest_updates;
    let why = Some(SectionError::Failed(ErrorCode::TooManyRequests));
    let mut shown = titles(section);
    shown.sort();
    // Every saved book is of the saved list.
    assert_eq!((shown, section.error), (numbered(1, 6), why));
    assert_eq!(state.status, Status::Ready);
}

#[test]
fn throttled_lists_show_the_saved_books_and_say_why() {
    run(throttled_lists_case());
}

/// A device that has seen the lists, restarted with a server that answers `status` to them.
async fn restarted_refused(status: u16) -> (HttpMock, Rig) {
    let first = server().await;
    serve_lists(&first, &safe(1, 3), &safe(4, 6)).await;
    let kept = Kept::new(SensitiveContent::Shown);
    let before = Rig::over(&first.uri(), &kept);
    settled(&before.home.open()).await;
    let api = server().await;
    mount(&api, "/books", ResponseTemplate::new(status)).await;
    let rig = Rig::over(&api.uri(), &kept);
    (api, rig)
}

#[test]
fn a_server_error_after_a_restart_shows_the_saved_books_and_says_why() {
    run(server_error_with_saved_books_case());
}

async fn server_error_with_saved_books_case() {
    let (api, rig) = restarted_refused(500).await;
    let screen = rig.home.open();
    let state = settled(&screen).await;
    assert_eq!(state.status, Status::Ready);
    let failed = Some(SectionError::Failed(ErrorCode::ServerError));
    let sections = [&state.latest_updates, &state.recently_added];
    assert_eq!(sections.map(|section| section.error), [failed, failed]);
    assert_saved_books_show(&state);
    assert_retry_renews(&api, &screen).await;
}

/// The server works again: Retry brings its books.
async fn assert_retry_renews(api: &HttpMock, screen: &Screen) {
    api.reset().await.expect("reset");
    serve_lists(api, &safe(7, 9), &safe(10, 12)).await;
    screen.retry();
    let renewed = until(screen, |state| state.latest_updates.error.is_none()).await;
    assert_eq!(titles(&renewed.latest_updates), numbered(7, 9));
}

fn assert_saved_books_show(state: &State) {
    let shown = [
        &state.latest_updates,
        &state.recently_added,
        &state.featured,
    ];
    assert_eq!(
        shown.map(|section| section.visibility),
        [Visibility::Shown; 3]
    );
    let mut latest = titles(&state.latest_updates);
    latest.sort();
    assert_eq!(latest, numbered(1, 6));
}

#[test]
fn a_refusal_about_what_was_asked_shows_no_saved_book() {
    run(refusals_case());
}

async fn refusals_case() {
    for (status, code) in [
        (401, ErrorCode::Unauthorized),
        (403, ErrorCode::NoAccess),
        (404, ErrorCode::NotFound),
    ] {
        let (_api, rig) = restarted_refused(status).await;
        let state = settled(&rig.home.open()).await;
        assert_eq!(state.status, Status::Failed(code), "{status}");
        assert!(state.latest_updates.books.is_empty(), "{status}");
    }
}
