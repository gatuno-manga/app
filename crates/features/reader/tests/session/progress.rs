//! What the session reports to the real `progress` crate on an in-memory store (#582): the open
//! per content type, the pages, the read mark asked for once per opened chapter, the kept page,
//! and the guest.

#![expect(
    clippy::too_many_lines,
    reason = "a scenario reads top to bottom: a failure fails the test"
)]

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use gatuno_core::UserId;
use gatuno_progress::{Completion, SyncState, UserKey};
use gatuno_reader::domain::{ContentType, State as Shown};
use gatuno_testkit::recorded_with;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, Request, ResponseTemplate};
use serde_json::json;

use super::common::{
    ADA, AKIRA, Rig, chapter, image_chapter, mount, mount_images, only_client_tasks_and, rig,
    rig_signed_in, run, settled,
};

fn guest() -> UserKey {
    UserKey::Guest
}

fn ada() -> UserKey {
    UserKey::User(UserId::new(ADA).expect("id"))
}

/// The saved page of chapter `number`, for `user`.
fn saved(rig: &Rig, user: &UserKey, number: u32) -> Option<(u32, Completion)> {
    let row = rig
        .progress
        .progress(user, &chapter(number))
        .expect("store");
    row.map(|each| (each.page, each.completion))
}

/// The revision of the read mark of chapter `number`, for `user`.
fn mark(rig: &Rig, user: &UserKey, number: u32) -> Option<u64> {
    let found = rig
        .progress
        .read_mark(user, &chapter(number))
        .expect("store");
    found.map(|each| each.revision)
}

fn text(number: u32) -> serde_json::Value {
    recorded_with("chapter-text", &json!({"id": chapter(number).as_str(), "bookId": AKIRA, "title": "T",
        "index": format!("{number}.00000"), "languageCode": "pt-BR", "contentType": "text", "content": "# Hi",
        "contentFormat": "markdown", "scrapingStatus": "ready"})).expect("recorded")
}

fn document(number: u32) -> serde_json::Value {
    recorded_with(
        "chapter-pdf",
        &json!({"id": chapter(number).as_str(), "bookId": AKIRA, "title": "D",
        "index": format!("{number}.00000"), "languageCode": "pt-BR", "contentType": "document",
        "documentPath": "https://cdn.example/v.epub", "documentFormat": "epub",
        "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

#[test]
fn the_open_of_an_image_chapter_is_reported_by_the_session_itself() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 5).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
        let row = rig.progress.progress(&guest(), &chapter(1)).expect("store");
        assert_eq!(row.and_then(|each| each.total_pages), Some(5));
    });
}

#[test]
fn a_text_chapter_is_reported_completed_on_open_and_read_once() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &text(2)).await;
        let screen = rig.reader.open(chapter(2), None);
        let state = settled(&screen).await;
        assert!(matches!(&state, Shown::Loaded(found) if found.content_type == ContentType::Text));
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 2), Some((0, Completion::Completed)));
        assert_eq!(mark(&rig, &guest(), 2), Some(1));
    });
}

#[test]
fn a_document_chapter_is_reported_on_open_and_is_not_complete() {
    run(async {
        let rig = rig().await;
        mount(&rig, 3, &document(3)).await;
        let screen = rig.reader.open(chapter(3), None);
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 3), Some((0, Completion::Reading)));
        assert_eq!(mark(&rig, &guest(), 3), None);
        screen.page_visible(7);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 3), Some((7, Completion::Reading)));
    });
}

#[test]
fn every_visible_page_is_reported_and_the_highest_stays() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(1);
        screen.page_visible(4);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((4, Completion::Reading)));
        screen.page_visible(2);
        screen.flush().await;
        assert_eq!(
            saved(&rig, &guest(), 1),
            Some((4, Completion::Reading)),
            "going back keeps the highest page"
        );
        assert_eq!(screen.current_page(), 2, "the reader is on page 2");
        screen.page_visible(9);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((9, Completion::Completed)));
    });
}

#[test]
fn a_page_past_the_end_is_ignored() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 3).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(screen.current_page(), 0);
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
    });
}

#[test]
fn the_read_mark_is_asked_for_once_per_opened_chapter_and_a_change_of_chapter_resets_it() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 5).await;
        mount_images(&rig, 2, 5).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(2);
        screen.flush().await;
        assert_eq!(mark(&rig, &ada(), 1), None, "60% is not read");
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(mark(&rig, &ada(), 1), Some(1), "80% is read");
        screen.page_visible(4);
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(mark(&rig, &ada(), 1), Some(1), "not asked for again");
        screen.change_chapter(chapter(2));
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(mark(&rig, &ada(), 2), None, "chapter 2 is at its start");
        screen.change_chapter(chapter(1));
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(
            mark(&rig, &ada(), 1),
            Some(2),
            "the chapter opened again is a new session: the guard is reset"
        );
    });
}

#[test]
fn a_signed_in_user_saves_under_their_key_and_the_rows_wait_to_be_sent() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 5).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(4);
        screen.flush().await;
        assert_eq!(saved(&rig, &ada(), 1), Some((4, Completion::Completed)));
        assert_eq!(saved(&rig, &guest(), 1), None);
        let waiting = rig.progress.unsynced_progress(&ada()).expect("store");
        assert_eq!(waiting.len(), 1);
        assert!(waiting.iter().all(|row| row.sync == SyncState::Unsynced));
        assert_eq!(
            rig.progress
                .unsynced_read_marks(&ada())
                .expect("store")
                .len(),
            1
        );
    });
}

#[test]
fn a_guest_keeps_everything_on_the_device_and_sends_nothing() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 5).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(4);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((4, Completion::Completed)));
        assert_eq!(
            mark(&rig, &guest(), 1),
            Some(1),
            "the mark is kept under the guest key"
        );
        assert!(
            rig.progress
                .unsynced_progress(&guest())
                .expect("store")
                .is_empty()
        );
        assert!(
            rig.progress
                .unsynced_read_marks(&guest())
                .expect("store")
                .is_empty()
        );
        let read = format!("/chapters/{}/read", chapter(1).as_str());
        assert_eq!(rig.api.request_count(&read).await, 0, "nothing is sent");
    });
}

#[test]
fn an_object_built_with_a_page_starts_at_it() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 5).await;
        let screen = rig.reader.open(chapter(1), Some(3));
        assert_eq!(screen.current_page(), 3, "already while it loads");
        let state = settled(&screen).await;
        assert!(matches!(&state, Shown::Loaded(found) if found.start_page == 3));
        assert_eq!(screen.current_page(), 3);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((3, Completion::Reading)));
        screen.page_visible(1);
        assert_eq!(screen.current_page(), 1);
    });
}

#[test]
fn without_a_page_the_object_resumes_at_the_kept_page_and_a_given_page_wins() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let first = rig.reader.open(chapter(1), None);
        settled(&first).await;
        first.page_visible(6);
        first.flush().await;
        drop(first);
        let again = rig.reader.open(chapter(1), None);
        let state = settled(&again).await;
        assert!(matches!(&state, Shown::Loaded(found) if found.start_page == 6));
        assert_eq!(again.current_page(), 6);
        let explicit = rig.reader.open(chapter(1), Some(2));
        let state = settled(&explicit).await;
        assert!(matches!(&state, Shown::Loaded(found) if found.start_page == 2));
        explicit.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((6, Completion::Reading)));
    });
}

#[test]
fn the_kept_page_is_the_users_own() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 10).await;
        let first = rig.reader.open(chapter(1), None);
        settled(&first).await;
        first.page_visible(5);
        first.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), None);
        let again = rig.reader.open(chapter(1), None);
        let state = settled(&again).await;
        assert!(matches!(&state, Shown::Loaded(found) if found.start_page == 5));
    });
}

#[test]
fn a_cancelled_scope_stores_nothing_more() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.flush().await;
        rig.progress.cancel(&rig.progress.scope());
        screen.page_visible(5);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
    });
}

#[test]
fn the_last_pages_are_saved_when_the_screen_closes() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(2);
        screen.page_visible(5);
        screen.close();
        screen.page_visible(8);
        only_client_tasks_and(0).await;
        assert_eq!(
            saved(&rig, &guest(), 1),
            Some((5, Completion::Reading)),
            "the flush saved what was reported, and a closed screen reports nothing"
        );
    });
}

/// Mounts chapter 1, whose answer the server holds until the sender is used.
async fn held_chapter(rig: &Rig) -> mpsc::Sender<()> {
    let (release, released) = mpsc::channel();
    let released = Mutex::new(released);
    let answer = ResponseTemplate::new(200)
        .insert_header("connection", "close")
        .set_body_json(image_chapter(1, 10));
    let held = move |_: &Request| after(&released, answer.clone());
    Mock::given(method("GET"))
        .and(path(format!("/chapters/{}", chapter(1).as_str())))
        .respond_with(held)
        .mount(rig.api.server())
        .await;
    release
}

fn after(released: &Mutex<mpsc::Receiver<()>>, answer: ResponseTemplate) -> ResponseTemplate {
    let turn = released.lock().expect("lock");
    turn.recv_timeout(Duration::from_secs(10))
        .expect("the test releases the answer");
    answer
}

#[test]
fn a_page_reported_while_loading_is_ignored() {
    run(async {
        let rig = rig().await;
        let answer = held_chapter(&rig).await;
        let screen = rig.reader.open(chapter(1), None);
        screen.page_visible(5);
        answer.send(()).expect("the server waits");
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
    });
}

/// The revision of the row of chapter `number`, for `user`: it rises on every write.
fn revision(rig: &Rig, user: &UserKey, number: u32) -> Option<u64> {
    let row = rig
        .progress
        .progress(user, &chapter(number))
        .expect("store");
    row.map(|each| each.revision)
}

#[test]
fn a_page_not_above_the_highest_reported_is_not_written() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(
            revision(&rig, &guest(), 1),
            Some(1),
            "the open is one write"
        );
        (1..=6).for_each(|page| screen.page_visible(page));
        screen.flush().await;
        let after_forward = revision(&rig, &guest(), 1).expect("row");
        assert!(
            after_forward <= 7,
            "at most one write per page: {after_forward}"
        );
        screen.page_visible(3);
        screen.page_visible(6);
        screen.page_visible(0);
        screen.flush().await;
        assert_eq!(
            revision(&rig, &guest(), 1),
            Some(after_forward),
            "a backwards swipe and a repeated page write nothing"
        );
        assert_eq!(saved(&rig, &guest(), 1), Some((6, Completion::Reading)));
        assert_eq!(
            screen.current_page(),
            0,
            "the screen still follows the reader"
        );
    });
}

#[test]
fn a_change_of_scope_mid_chapter_gets_one_new_writer_and_the_reports_go_on() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(2);
        screen.flush().await;
        assert_eq!(saved(&rig, &ada(), 1), Some((2, Completion::Reading)));
        drop(rig.session.detach());
        screen.page_visible(5);
        screen.flush().await;
        assert_eq!(
            saved(&rig, &guest(), 1),
            Some((5, Completion::Reading)),
            "the page is saved under the new scope"
        );
        assert_eq!(saved(&rig, &ada(), 1), Some((2, Completion::Reading)));
        screen.page_visible(7);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((7, Completion::Reading)));
    });
}

#[test]
fn a_second_change_of_scope_stops_the_reports() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        drop(rig.session.detach());
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((3, Completion::Reading)));
        drop(rig.session.detach());
        screen.page_visible(6);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((3, Completion::Reading)));
    });
}
