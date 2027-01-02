//! `HOME-C19`, `HOME-C20`, `HOME-G7`: the three lists follow the sensitive-content rule of
//! `content`, and a change of the setting reloads them.

use gatuno_home::domain::{State, Status, Visibility};
use gatuno_preferences::SensitiveContent;
use gatuno_testkit::wiremock::matchers::{method, path, query_param};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, recorded_with};
use serde_json::{Value, json};

use super::common::{
    ADA, Kept, Rig, book_json, list_requests, numbered, run, safe, serve_details, serve_lists,
    server, settled, titles, until,
};

/// Books 1 to 3 are safe, book 4 is violent.
fn mixed() -> Vec<Value> {
    let mut books = safe(1, 3);
    books.push(book_json(4, &["violence"]));
    books
}

/// A server whose lists hold the violent book unless the request asks for `Safe` books only.
async fn filtering() -> HttpMock {
    let api = server().await;
    serve_lists(&api, &mixed(), &mixed()).await;
    for order_by in ["updatedAt", "createdAt"] {
        let body = recorded_with(
            "books",
            &json!({
                "data": safe(1, 3), "metadata": {"total": 3, "page": 1, "lastPage": 1}
            }),
        )
        .expect("recorded");
        Mock::given(method("GET"))
            .and(path("/books"))
            .and(query_param("orderBy", order_by))
            .and(query_param("sensitiveContent", "Safe"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .with_priority(1)
            .mount(api.server())
            .await;
    }
    api
}

#[test]
fn hidden_the_three_lists_hold_safe_books_only() {
    run(hidden_the_three_lists_hold_safe_books_only_case());
}

async fn hidden_the_three_lists_hold_safe_books_only_case() {
    let api = filtering().await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.latest_updates), numbered(1, 3));
    assert_eq!(titles(&state.recently_added), numbered(1, 3));
    assert_eq!(titles(&state.featured), numbered(1, 3));
}

#[test]
fn hidden_a_sensitive_book_the_server_sends_anyway_is_in_no_list() {
    run(hidden_a_sensitive_book_the_server_sends_anyway_is_in_no_list_case());
}

async fn hidden_a_sensitive_book_the_server_sends_anyway_is_in_no_list_case() {
    let api = server().await;
    serve_lists(&api, &mixed(), &[book_json(4, &["violence"])]).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.latest_updates), numbered(1, 3));
    assert_eq!(titles(&state.featured), numbered(1, 3));
    assert_eq!(state.recently_added.visibility, Visibility::Hidden);
}

/// Books 1 to 3 as every released api sends them up to v1.18.1: without their relations.
fn bare() -> Vec<Value> {
    let mut books = safe(1, 3);
    for book in &mut books {
        let fields = book.as_object_mut().expect("object");
        fields.retain(|key, _| !["authors", "tags", "sensitiveContent"].contains(&key.as_str()));
    }
    books
}

#[test]
fn hidden_the_lists_of_a_server_that_sends_no_classes_are_not_empty() {
    run(hidden_the_lists_of_a_server_that_sends_no_classes_are_not_empty_case());
}

async fn hidden_the_lists_of_a_server_that_sends_no_classes_are_not_empty_case() {
    let api = server().await;
    serve_lists(&api, &bare(), &bare()).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.latest_updates), numbered(1, 3));
    assert_eq!(titles(&state.recently_added), numbered(1, 3));
    assert_eq!(state.status, Status::Ready);
}

#[test]
fn shown_the_lists_hold_every_book() {
    run(shown_the_lists_hold_every_book_case());
}

async fn shown_the_lists_hold_every_book_case() {
    let api = filtering().await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    let state = settled(&rig.home.open()).await;
    assert_eq!(titles(&state.latest_updates), numbered(1, 4));
}

fn latest_is_safe(state: &State) -> bool {
    titles(&state.latest_updates) == numbered(1, 3)
}

fn latest_is_everything(state: &State) -> bool {
    titles(&state.latest_updates) == numbered(1, 4)
}

fn hide(rig: &Rig) {
    rig.settings
        .set_sensitive_content(SensitiveContent::Hidden)
        .expect("value");
}

fn show(rig: &Rig) {
    rig.settings
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("value");
}

#[test]
fn hiding_reloads_the_three_sections_once_each() {
    run(hiding_case());
}

async fn hiding_case() {
    let api = filtering().await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    let screen = rig.home.open();
    settled(&screen).await;
    let before = list_requests(&api).await;
    hide(&rig);
    let hidden = until(&screen, latest_is_safe).await;
    let read = (titles(&hidden.featured), titles(&hidden.recently_added));
    assert_eq!(read, (numbered(1, 3), numbered(1, 3)));
    assert_eq!(list_requests(&api).await, before.saturating_add(2));
}

#[test]
fn showing_again_reloads_them_with_the_violent_book_back() {
    run(showing_case());
}

async fn showing_case() {
    let api = filtering().await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Hidden));
    let screen = rig.home.open();
    settled(&screen).await;
    show(&rig);
    let shown = until(&screen, latest_is_everything).await;
    assert_eq!(shown.status, Status::Ready);
}

#[test]
fn what_the_old_rule_chose_is_not_shown_while_the_new_one_loads() {
    run(what_the_old_rule_chose_is_not_shown_while_the_new_one_loads_case());
}

async fn what_the_old_rule_chose_is_not_shown_while_the_new_one_loads_case() {
    let api = filtering().await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    let screen = rig.home.open();
    settled(&screen).await;
    rig.settings
        .set_sensitive_content(SensitiveContent::Hidden)
        .expect("value");
    let state = until(&screen, |state| {
        state.latest_updates.visibility == Visibility::Loading
            || titles(&state.latest_updates) == numbered(1, 3)
    })
    .await;
    assert!(
        !titles(&state.latest_updates).contains(&"Book 4".to_owned()),
        "the violent book is gone at once"
    );
}

#[test]
fn a_change_of_the_setting_leaves_continue_reading_alone() {
    run(a_change_of_the_setting_leaves_continue_reading_alone_case());
}

async fn a_change_of_the_setting_leaves_continue_reading_alone_case() {
    let api = filtering().await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    rig.sign_in(ADA);
    serve_details(&api, &book_json(4, &["violence"])).await;
    rig.see(4).await;
    rig.read(4, 4);
    let screen = rig.home.open();
    settled(&screen).await;
    rig.settings
        .set_sensitive_content(SensitiveContent::Hidden)
        .expect("value");
    let state = until(&screen, |state| {
        titles(&state.latest_updates) == numbered(1, 3)
    })
    .await;
    assert_eq!(titles(&state.continue_reading), ["Book 4"]);
}
