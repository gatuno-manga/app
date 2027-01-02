//! The number in the button and "N of M read" on an open screen (`BOOK-C22`, `BOOK-C23`): they
//! follow what is saved and marked, and are those of the user of the session.

use std::sync::Arc;

use gatuno_book_details::domain::{Details, Primary, ReadCount};
use gatuno_progress::HttpSync;
use gatuno_testkit::recorded;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use serde_json::json;

use super::common::{
    AKIRA, Rig, akira, chapter, details_where, loaded, rig, rig_signed_in, run, same, save,
};

fn header(details: &Details) -> (Option<f64>, Option<(u32, u32)>) {
    let read = details.read.map(|ReadCount { read, total }| (read, total));
    (details.primary_number, read)
}

fn says(number: Option<f64>, read: (u32, u32)) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| header(details) == (number, Some(read))
}

#[test]
fn a_book_not_started_says_none_of_its_chapters_is_read() {
    run(async {
        let rig = rig().await;
        let details = loaded(&rig.details.open(akira())).await;
        same(header(&details), (Some(1.0), Some((0, 3))));
    });
}

#[test]
fn a_save_and_a_read_mark_move_the_header_of_an_open_screen() {
    run(async {
        let rig = rig().await;
        let screen = rig.details.open(akira());
        loaded(&screen).await;
        save(&rig, 2, (4, 10));
        details_where(&screen, says(Some(2.0), (0, 3))).await;
        rig.mark(1);
        details_where(&screen, says(Some(2.0), (1, 3))).await;
    });
}

#[test]
fn after_a_finished_chapter_the_number_is_the_one_of_the_next() {
    run(async {
        let rig = rig().await;
        save(&rig, 1, (9, 10));
        let screen = rig.details.open(akira());
        details_where(&screen, |each| each.primary_number == Some(2.0)).await;
    });
}

#[test]
fn a_chapter_this_device_never_saw_has_no_number() {
    run(async {
        let rig = rig().await;
        save(&rig, 9, (4, 10));
        let details = loaded(&rig.details.open(akira())).await;
        let resumed = Primary::Continue {
            chapter: chapter(9),
            page: 4,
        };
        same(details.primary, resumed);
        same(details.primary_number, None);
    });
}

#[test]
fn a_book_whose_chapters_are_all_marked_offers_nothing() {
    run(async {
        let rig = rig().await;
        let screen = rig.details.open(akira());
        loaded(&screen).await;
        save(&rig, 2, (4, 10));
        (1..=3).for_each(|number| rig.mark(number));
        let details = details_where(&screen, says(None, (3, 3))).await;
        same(details.primary, Primary::Finished);
    });
}

/// The server answers a pull with a row of Ada: chapter `number` left at page 4 of 10.
async fn pulls(rig: &Rig, number: u32) {
    let mut body = recorded("sync-run").expect("recorded");
    let mut row = body["readingProgress"]["synced"][0].clone();
    row["chapterId"] = json!(chapter(number).as_str());
    row["bookId"] = json!(AKIRA);
    row["pageIndex"] = json!(4);
    row["totalPages"] = json!(10);
    body["readingProgress"]["synced"] = json!([row]);
    let answer = ResponseTemplate::new(201).set_body_json(body);
    let sync = Mock::given(method("POST")).and(path("/sync"));
    sync.respond_with(answer).mount(rig.api.server()).await;
    let server = HttpSync::new(Arc::clone(&rig.http));
    rig.progress.begin().pull(&server).await.expect("pulled");
}

#[test]
fn a_pull_moves_the_header_of_an_open_screen() {
    run(async {
        let rig = rig_signed_in().await;
        let screen = rig.details.open(akira());
        details_where(&screen, says(Some(1.0), (0, 3))).await;
        pulls(&rig, 2).await;
        details_where(&screen, says(Some(2.0), (0, 3))).await;
    });
}
