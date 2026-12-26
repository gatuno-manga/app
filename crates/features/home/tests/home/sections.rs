//! `HOME-C2`, `HOME-C6`, `HOME-C7`, `HOME-C10`, `HOME-G3`: what the three lists show and how
//! they load.

use gatuno_core::ErrorCode;
use gatuno_home::Screen;
use gatuno_home::domain::{
    SectionError, Sort, SortDirection, SortField, State, Status, Visibility,
};
use gatuno_preferences::SensitiveContent;
use gatuno_testkit::wiremock::matchers::{method, path, query_param};
use gatuno_testkit::wiremock::{Mock, Request, ResponseTemplate};
use gatuno_testkit::{HttpMock, RefusedPort, SilentPort};

use super::common::{
    Kept, Rig, list_requests, numbered, run, safe, serve_lists, server, settled, titles, until,
};

fn rig_for(uri: &str) -> Rig {
    Rig::over(uri, &Kept::new(SensitiveContent::Shown))
}

#[test]
fn a_new_screen_is_loading_before_any_io() {
    run(async { a_new_screen_is_loading_before_any_io_case() });
}

fn a_new_screen_is_loading_before_any_io_case() {
    // Takes the requests and never answers, so no answer comes before the state is read.
    let silent = SilentPort::mute(RefusedPort::bind().expect("port")).expect("silent");
    let rig = rig_for(&silent.uri());
    let screen = rig.home.open();
    let state = screen.state();
    assert_eq!(state.status, Status::Loading);
    for section in [
        &state.featured,
        &state.latest_updates,
        &state.recently_added,
    ] {
        assert_eq!(section.visibility, Visibility::Loading);
        assert!(section.books.is_empty());
    }
    assert_eq!(
        state.continue_reading.visibility,
        Visibility::Hidden,
        "a guest"
    );
}

#[test]
fn featured_is_the_first_five_books_of_latest_updates() {
    run(featured_is_the_first_five_books_of_latest_updates_case());
}

async fn featured_is_the_first_five_books_of_latest_updates_case() {
    let api = server().await;
    serve_lists(&api, &safe(1, 12), &safe(13, 24)).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    let state = settled(&screen).await;
    assert_eq!(titles(&state.featured), numbered(1, 5));
    assert_eq!(titles(&state.latest_updates), numbered(1, 12));
    assert_eq!(titles(&state.recently_added), numbered(13, 24));
    assert_eq!(state.status, Status::Ready);
}

#[test]
fn the_lists_ask_for_twelve_books_ordered_by_update_and_by_creation_date_newest_first() {
    run(the_lists_ask_for_twelve_books_ordered_by_update_and_by_creation_date_newest_first_case());
}

async fn the_lists_ask_for_twelve_books_ordered_by_update_and_by_creation_date_newest_first_case() {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    settled(&screen).await;
    let seen = api.requests_to("/books").await;
    let asked = |order: &str| seen.iter().any(|each| asks(each, order));
    assert!(asked("updatedAt"), "latest updates");
    assert!(asked("createdAt"), "recently added");
}

#[test]
fn each_section_says_its_sort_as_plain_values() {
    run(each_section_says_its_sort_as_plain_values_case());
}

async fn each_section_says_its_sort_as_plain_values_case() {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    let state = settled(&screen).await;
    let sort = |field| {
        Some(Sort {
            field,
            direction: SortDirection::Descending,
        })
    };
    assert_eq!(state.latest_updates.sort, sort(SortField::UpdatedAt));
    assert_eq!(state.recently_added.sort, sort(SortField::CreatedAt));
    assert_eq!(state.featured.sort, state.latest_updates.sort);
    assert_eq!(state.continue_reading.sort, None);
}

#[test]
fn an_empty_section_that_is_not_loading_is_hidden() {
    run(an_empty_section_that_is_not_loading_is_hidden_case());
}

async fn an_empty_section_that_is_not_loading_is_hidden_case() {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &[]).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    let state = settled(&screen).await;
    assert_eq!(state.recently_added.visibility, Visibility::Hidden);
    assert_eq!(state.latest_updates.visibility, Visibility::Shown);
    assert_eq!(state.status, Status::Ready);
}

#[test]
fn a_server_with_no_book_is_the_empty_status() {
    run(a_server_with_no_book_is_the_empty_status_case());
}

async fn a_server_with_no_book_is_the_empty_status_case() {
    let api = server().await;
    serve_lists(&api, &[], &[]).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    let state = settled(&screen).await;
    assert_eq!(state.status, Status::Empty);
    assert_eq!(state.latest_updates.visibility, Visibility::Hidden);
}

/// Whether a request is for the 12 books newest first in the order of `order`.
fn asks(request: &Request, order: &str) -> bool {
    let pairs: Vec<(String, String)> = request
        .url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let has = |key: &str, value: &str| {
        pairs
            .iter()
            .any(|(each, found)| each == key && found == value)
    };
    has("orderBy", order) && has("order", "DESC") && has("limit", "12")
}

/// Mounts a list that answers once with `first` and then fails with a 500.
async fn then_failing(api: &gatuno_testkit::HttpMock, order_by: &str, first: &[serde_json::Value]) {
    let total = u32::try_from(first.len()).expect("count");
    let body = serde_json::json!({
        "data": first, "metadata": {"total": total, "page": 1, "lastPage": 1}
    });
    let route = || {
        Mock::given(method("GET"))
            .and(path("/books"))
            .and(query_param("orderBy", order_by))
    };
    route()
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .up_to_n_times(1)
        .mount(api.server())
        .await;
    route()
        .respond_with(ResponseTemplate::new(500))
        .mount(api.server())
        .await;
}

/// A home whose lists answer once and then fail, settled on the books of the first answer.
async fn failing_after_one_answer() -> (HttpMock, Rig, Screen) {
    let api = server().await;
    then_failing(&api, "updatedAt", &safe(1, 3)).await;
    then_failing(&api, "createdAt", &safe(4, 6)).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    settled(&screen).await;
    (api, rig, screen)
}

fn latest_failed(state: &State) -> bool {
    state.latest_updates.error.is_some()
}

fn latest_works(state: &State) -> bool {
    state.latest_updates.error.is_none()
}

#[test]
fn a_failed_refresh_keeps_the_books_and_says_why_without_going_back_to_loading() {
    run(a_failed_refresh_case());
}

async fn a_failed_refresh_case() {
    let (_api, _rig, screen) = failing_after_one_answer().await;
    screen.reload();
    let failed = until(&screen, latest_failed).await;
    let kept = (
        titles(&failed.latest_updates),
        titles(&failed.recently_added),
        failed.latest_updates.visibility,
        failed.status,
    );
    assert_eq!(
        kept,
        (
            numbered(1, 3),
            numbered(4, 6),
            Visibility::Shown,
            Status::Ready
        )
    );
    let errors = (failed.latest_updates.error, failed.featured.error);
    assert_eq!(
        errors,
        (Some(SectionError::Failed(ErrorCode::ServerError)), None)
    );
}

#[test]
fn a_refresh_that_works_clears_the_error() {
    run(a_refresh_that_works_case());
}

async fn a_refresh_that_works_case() {
    let (api, _rig, screen) = failing_after_one_answer().await;
    screen.reload();
    until(&screen, latest_failed).await;
    api.reset().await.expect("reset");
    serve_lists(&api, &safe(7, 9), &safe(10, 12)).await;
    screen.retry();
    let state = until(&screen, latest_works).await;
    assert_eq!(titles(&state.latest_updates), numbered(7, 9));
}

#[test]
fn both_lists_failing_with_nothing_to_keep_is_the_failed_status_and_hides_the_sections() {
    run(both_lists_failing_with_nothing_to_keep_is_the_failed_status_and_hides_the_sections_case());
}

async fn both_lists_failing_with_nothing_to_keep_is_the_failed_status_and_hides_the_sections_case()
{
    let api = server().await;
    let failing = ResponseTemplate::new(500);
    let route = Mock::given(method("GET")).and(path("/books"));
    route.respond_with(failing).mount(api.server()).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    let state = settled(&screen).await;
    assert_eq!(state.status, Status::Failed(ErrorCode::ServerError));
    assert_eq!(state.latest_updates.visibility, Visibility::Hidden);
    assert_eq!(state.featured.visibility, Visibility::Hidden);
}

/// A settled home on a server that has the lists, and how many list requests it got so far.
async fn settled_home() -> (HttpMock, Rig, Screen, usize) {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = rig_for(&api.uri());
    let screen = rig.home.open();
    settled(&screen).await;
    let before = list_requests(&api).await;
    (api, rig, screen, before)
}

#[test]
fn retry_loads_nothing_when_nothing_failed() {
    run(retry_case());
}

async fn retry_case() {
    let (api, _rig, screen, before) = settled_home().await;
    screen.retry();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(list_requests(&api).await, before);
}

#[test]
fn reload_loads_every_section_again() {
    run(reload_case());
}

async fn reload_case() {
    let (api, _rig, screen, before) = settled_home().await;
    screen.reload();
    wait_for_requests(&api, before.saturating_add(2)).await;
}

async fn wait_for_requests(api: &HttpMock, count: usize) {
    while list_requests(api).await < count {
        tokio::task::yield_now().await;
    }
}
