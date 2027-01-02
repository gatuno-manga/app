//! What the session reports to the real `progress` crate on an in-memory store (#582): the open
//! per content type, the pages, the read mark asked for once per opened chapter, the kept page,
//! and the guest.

#![expect(
    clippy::too_many_lines,
    reason = "a scenario reads top to bottom: a failure fails the test"
)]

use std::sync::{Mutex, mpsc};
use std::time::Duration;

use gatuno_content::ChapterKind;
use gatuno_core::{BookId, ServerAddress, UserId};
use gatuno_progress::{ChapterProgress, Completion, Save, SyncState, Target, UserKey};
use gatuno_reader::application::{Finished, Screen};
use gatuno_reader::domain::State as Shown;
use gatuno_session::{Credentials, Token};
use gatuno_testkit::recorded_with;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, Request, ResponseTemplate};
use serde_json::json;

use super::common::{
    ADA, AKIRA, Rig, chapter, download, image_chapter, mount, mount_images, only_client_tasks_and,
    rig, rig_signed_in, run, settled,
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

/// Stores a row of chapter `number` as a pull would leave it: a page of `total` from elsewhere.
fn keep(rig: &Rig, number: u32, (page, total): (u32, Option<u32>)) {
    let target = Target {
        book: BookId::new(AKIRA).expect("id"),
        chapter: chapter(number),
        kind: ChapterKind::Image,
        total_pages: total,
    };
    rig.progress
        .save(
            &rig.progress.scope(),
            &Save {
                target,
                page,
                furthest: page,
            },
        )
        .expect("saved");
}

/// The whole row of chapter `number`, for the guest.
fn row(rig: &Rig, number: u32) -> Option<ChapterProgress> {
    rig.progress
        .progress(&guest(), &chapter(number))
        .expect("store")
}

/// The page the loaded chapter starts at.
async fn starts_at(screen: &Screen) -> Option<u32> {
    match settled(screen).await {
        Shown::Loaded(found) => Some(found.start_page),
        _ => None,
    }
}

/// The number of pages of the loaded chapter.
async fn page_count(screen: &Screen) -> Option<usize> {
    match settled(screen).await {
        Shown::Loaded(found) => Some(found.pages.len()),
        _ => None,
    }
}

/// Opens chapter `number` and shows some pages of it.
async fn leafed(rig: &Rig, number: u32) -> Screen {
    let screen = rig.reader.open(chapter(number), None);
    settled(&screen).await;
    screen.page_visible(0);
    screen.page_visible(7);
    screen.flush().await;
    screen
}

#[test]
fn a_document_chapter_stores_nothing_and_a_text_chapter_takes_no_page() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &text(2)).await;
        mount(&rig, 3, &document(3)).await;
        leafed(&rig, 2).await;
        leafed(&rig, 3).await;
        let text = row(&rig, 2).map(|each| (each.page, each.completion));
        assert_eq!(text, Some((0, Completion::Reading)), "what the open stored");
        assert_eq!(row(&rig, 3), None);
        let marks = (mark(&rig, &guest(), 2), mark(&rig, &guest(), 3));
        assert_eq!(marks, (None, None));
    });
}

#[test]
fn a_text_and_a_document_chapter_replace_no_stored_page() {
    run(async {
        let rig = rig().await;
        mount(&rig, 2, &text(2)).await;
        mount(&rig, 3, &document(3)).await;
        keep(&rig, 2, (4, Some(9)));
        keep(&rig, 3, (4, Some(9)));
        let before = (row(&rig, 2), row(&rig, 3));
        leafed(&rig, 2).await;
        let document = leafed(&rig, 3).await.mark_finished().await;
        assert_eq!(document, Finished::Nothing);
        assert_eq!((row(&rig, 2), row(&rig, 3)), before);
        assert_eq!(mark(&rig, &guest(), 3), None, "nobody has seen it");
    });
}

#[test]
fn going_back_is_saved_and_the_last_page_completes_the_chapter() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 12).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(9);
        screen.flush().await;
        let before = revision(&rig, &ada(), 1).expect("row");
        screen.page_visible(3);
        screen.flush().await;
        let kept = rig.progress.progress(&ada(), &chapter(1)).expect("store");
        let kept = kept.expect("row");
        assert_eq!((kept.page, kept.sync), (3, SyncState::Unsynced));
        assert_eq!(kept.revision, before.saturating_add(1));
        assert_eq!(screen.current_page(), 3);
        screen.page_visible(11);
        screen.flush().await;
        assert_eq!(saved(&rig, &ada(), 1), Some((11, Completion::Completed)));
        screen.page_visible(2);
        screen.flush().await;
        assert_eq!(
            saved(&rig, &ada(), 1),
            Some((2, Completion::Completed)),
            "completed is not taken back"
        );
    });
}

#[test]
fn a_finished_chapter_opens_at_the_top_and_closing_it_leaves_its_last_page() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        keep(&rig, 1, (9, Some(10)));
        let before = row(&rig, 1);
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(starts_at(&screen).await, Some(0));
        screen.page_visible(0);
        screen.page_visible(0);
        screen.flush().await;
        screen.close();
        assert_eq!(row(&rig, 1), before);
        assert_eq!(mark(&rig, &guest(), 1), None, "opening marks nothing");
    });
}

#[test]
fn a_finished_chapter_read_again_is_saved_from_page_one_on_also_back_at_the_top() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        keep(&rig, 1, (9, Some(10)));
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(0);
        screen.page_visible(1);
        screen.page_visible(2);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((2, Completion::Completed)));
        drop(screen);
        let again = rig.reader.open(chapter(1), None);
        assert_eq!(starts_at(&again).await, Some(2), "it goes on where it was");
        again.page_visible(2);
        again.page_visible(0);
        again.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Completed)));
    });
}

#[test]
fn the_page_a_chapter_opens_at_and_the_pages_on_the_way_to_it_are_not_saved() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        keep(&rig, 1, (6, Some(10)));
        let before = row(&rig, 1);
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(starts_at(&screen).await, Some(6));
        (0..=6).for_each(|page| screen.page_visible(page));
        screen.flush().await;
        assert_eq!(row(&rig, 1), before);
        screen.page_visible(5);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((5, Completion::Reading)));
    });
}

#[test]
fn a_kept_page_past_the_end_opens_the_last_page_and_is_not_a_save() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 5).await;
        keep(&rig, 1, (7, Some(10)));
        let before = row(&rig, 1);
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(starts_at(&screen).await, Some(4));
        screen.page_visible(4);
        screen.flush().await;
        assert_eq!(row(&rig, 1), before);
        assert_eq!(mark(&rig, &guest(), 1), None);
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(
            row(&rig, 1).map(|each| (each.page, each.total_pages)),
            Some((3, Some(5)))
        );
    });
}

#[test]
fn the_finished_command_has_stored_the_end_of_the_chapter_when_it_returns() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(3);
        assert_eq!(screen.mark_finished().await, Finished::Stored);
        assert_eq!(saved(&rig, &ada(), 1), Some((9, Completion::Completed)));
        assert_eq!(mark(&rig, &ada(), 1), Some(1));
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(
            saved(&rig, &ada(), 1),
            Some((9, Completion::Completed)),
            "the page that was left is not a move"
        );
        screen.page_visible(2);
        screen.flush().await;
        assert_eq!(
            saved(&rig, &ada(), 1),
            Some((2, Completion::Completed)),
            "back in the chapter the reader moves on"
        );
        assert_eq!(mark(&rig, &ada(), 1), Some(1), "once per opened chapter");
    });
}

#[test]
fn the_finished_command_gives_a_text_over_the_parser_limit_the_read_mark_alone() {
    run(async {
        let rig = rig().await;
        let mut huge = text(2);
        huge["content"] = json!("w ".repeat(1_048_577));
        mount(&rig, 2, &huge).await;
        let screen = rig.reader.open(chapter(2), None);
        assert_eq!(page_count(&screen).await, Some(0), "nothing is drawn");
        assert_eq!(screen.mark_finished().await, Finished::Stored);
        assert_eq!(row(&rig, 2), None);
        assert_eq!(mark(&rig, &guest(), 2), Some(1));
    });
}

#[test]
fn the_finished_command_does_nothing_with_no_open_chapter() {
    run(async {
        let rig = rig().await;
        let answer = held_chapter(&rig).await;
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(screen.mark_finished().await, Finished::Nothing);
        answer.send(()).expect("the server waits");
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
        screen.close();
        assert_eq!(screen.mark_finished().await, Finished::Nothing);
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
        assert_eq!(mark(&rig, &guest(), 1), None);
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
fn the_read_mark_is_asked_for_once_per_opened_chapter_and_a_reload_resets_it() {
    run(async {
        let rig = rig_signed_in().await;
        mount_images(&rig, 1, 5).await;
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
        screen.retry();
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(mark(&rig, &ada(), 1), Some(1), "the open stores nothing");
        screen.page_visible(4);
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
        assert_eq!(screen.current_page(), 3, "page 1 is on the way to it");
        screen.page_visible(3);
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
fn a_repeated_page_is_not_written() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(0);
        screen.flush().await;
        assert_eq!(
            revision(&rig, &guest(), 1),
            Some(1),
            "the open is one write"
        );
        screen.page_visible(6);
        screen.flush().await;
        screen.page_visible(6);
        screen.flush().await;
        assert_eq!(revision(&rig, &guest(), 1), Some(2));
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

/// Signs `user` in, as after a sign-in. The token is not signed: its payload names the user.
fn sign_in(rig: &Rig) -> UserKey {
    let payload = concat!(
        "eyJzdWIiOiJiYmJiYmJiYi0wMDAwLTQwMDAtODAwMC0wMDAwMDAwMDAwMDIi",
        "LCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMH0"
    );
    let access = Token::new(format!("eyJhbGciOiJub25lIn0.{payload}.sig"));
    let server = ServerAddress::new(&rig.api.uri()).expect("address");
    let held = Credentials::new(server.origin().clone(), access, Token::new("refresh"));
    rig.session.store_sign_in(held).expect("stored");
    UserKey::User(UserId::new("bbbbbbbb-0000-4000-8000-000000000002").expect("id"))
}

#[test]
fn a_guest_who_signs_in_while_reading_does_not_replace_the_row_of_the_account() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let bob = sign_in(&rig);
        keep(&rig, 1, (8, Some(10)));
        let own = rig.progress.progress(&bob, &chapter(1)).expect("store");
        drop(rig.session.detach());
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(2);
        screen.flush().await;
        sign_in(&rig);
        screen.page_visible(3);
        screen.page_visible(4);
        screen.flush().await;
        assert_eq!(
            rig.progress.progress(&bob, &chapter(1)).expect("store"),
            own
        );
        assert_eq!(saved(&rig, &guest(), 1), Some((2, Completion::Reading)));
        assert_eq!(screen.mark_finished().await, Finished::Nothing);
        assert_eq!(mark(&rig, &bob, 1), None);
    });
}

#[test]
fn a_guest_who_signs_in_while_reading_goes_on_in_an_account_with_no_row() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 10).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page_visible(2);
        screen.flush().await;
        let bob = sign_in(&rig);
        screen.page_visible(5);
        screen.flush().await;
        screen.page_visible(3);
        screen.flush().await;
        assert_eq!(saved(&rig, &bob, 1), Some((3, Completion::Reading)));
    });
}

#[test]
fn a_chapter_that_grew_goes_on_at_the_kept_page_and_one_read_to_its_last_page_opens_at_the_top() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 14).await;
        keep(&rig, 1, (9, Some(10)));
        let grown = rig.reader.open(chapter(1), None);
        assert_eq!(starts_at(&grown).await, Some(9));
        mount_images(&rig, 2, 10).await;
        // The website stores most of its pages with no total, which the api keeps as 0.
        keep(&rig, 2, (9, Some(0)));
        let finished = rig.reader.open(chapter(2), None);
        assert_eq!(starts_at(&finished).await, Some(0));
    });
}

#[test]
fn a_chapter_of_one_page_with_an_unfinished_row_is_completed_by_showing_it() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        keep(&rig, 1, (0, None));
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Reading)));
        screen.page_visible(0);
        screen.flush().await;
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Completed)));
        assert_eq!(mark(&rig, &guest(), 1), Some(1));
        let before = row(&rig, 1);
        let again = rig.reader.open(chapter(1), None);
        settled(&again).await;
        again.page_visible(0);
        again.flush().await;
        assert_eq!(row(&rig, 1), before, "a completed one stays as it is");
    });
}

/// Opens the downloaded chapter 1, shows the page it opens at, and closes.
async fn glance_at_the_copy(rig: &Rig) -> Option<u32> {
    let screen = rig.reader.open(chapter(1), None);
    let page = starts_at(&screen).await;
    screen.page_visible(page.unwrap_or(0));
    screen.flush().await;
    screen.close();
    page
}

#[test]
fn a_position_past_the_pages_of_the_copy_opens_at_its_end_and_stays_as_it_was() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        download(&rig, 1, 2).await;
        keep(&rig, 1, (3, Some(5)));
        let before = row(&rig, 1);
        assert_eq!(glance_at_the_copy(&rig).await, Some(1));
        assert_eq!(row(&rig, 1), before);
    });
}

#[test]
fn a_copy_of_one_page_does_not_take_the_position_of_a_longer_chapter() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        download(&rig, 1, 1).await;
        keep(&rig, 1, (3, Some(5)));
        let before = row(&rig, 1);
        assert_eq!(glance_at_the_copy(&rig).await, Some(0));
        assert_eq!(row(&rig, 1), before);
    });
}

#[test]
fn a_copy_of_one_page_leaves_the_first_page_of_a_longer_chapter() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        download(&rig, 1, 1).await;
        keep(&rig, 1, (0, Some(5)));
        let before = row(&rig, 1);
        assert_eq!(glance_at_the_copy(&rig).await, Some(0));
        assert_eq!(row(&rig, 1), before);
    });
}

/// With no total on the row, its page alone says the row is past the copy.
#[test]
fn a_copy_of_one_page_leaves_a_row_on_the_page_after_it() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        download(&rig, 1, 1).await;
        keep(&rig, 1, (1, None));
        let before = row(&rig, 1);
        glance_at_the_copy(&rig).await;
        assert_eq!(row(&rig, 1), before);
    });
}

#[test]
fn a_chapter_read_online_that_shrank_to_one_page_is_read_by_showing_it() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        keep(&rig, 1, (3, Some(5)));
        assert_eq!(glance_at_the_copy(&rig).await, Some(0));
        assert_eq!(saved(&rig, &guest(), 1), Some((0, Completion::Completed)));
    });
}
