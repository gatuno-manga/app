//! The chapter session: what opens, in which state, and the commands on the object.

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::ErrorCode;
use gatuno_reader::domain::{
    ContentType, NotReady, Offline, PageError, PageInfo, Source, State as Shown,
};
use gatuno_testkit::recorded_with;
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::json;

use super::common::{
    AKIRA, ask, chapter, document_chapter, mount, mount_images, mount_images_held,
    only_client_tasks_and, page_requests, request_arrived, rig, run, serve, serve_once, settled,
    text_chapter,
};

fn loaded(state: &Shown) -> &gatuno_reader::domain::Loaded {
    match state {
        Shown::Loaded(found) => found,
        other => panic!("the chapter did not open: {other:?}"),
    }
}

#[test]
fn a_guest_opens_an_image_chapter_with_its_pages_and_their_metadata() {
    run(async {
        let rig = rig().await;
        let hold = mount_images_held(&rig, 1, 3).await;
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(screen.state(), Shown::Loading, "at once, before any I/O");
        drop(hold);
        let state = settled(&screen).await;
        let opened = loaded(&state);
        assert_eq!(opened.content_type, ContentType::Image);
        assert_eq!(opened.source, Source::Online);
        assert_eq!(opened.start_page, 0, "a missing page is 0");
        assert_eq!(opened.title.as_deref(), Some("Chapter 1"));
        assert_eq!(opened.pages.len(), 3);
        let second = PageInfo {
            position: 1,
            width: Some(800),
            height: Some(1200),
            blur_hash: Some("LEHV6n".to_owned()),
        };
        assert_eq!(opened.pages.get(1), Some(&second));
    });
}

/// The top bar names the book and, for a chapter with no title, the chapter by its number.
#[test]
fn an_opened_chapter_says_its_number_and_the_saved_title_of_its_book() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        let opened = loaded(&state);
        let book = gatuno_core::BookId::new(AKIRA).expect("id");
        let saved = rig.content.book(&book).expect("store").expect("cached");
        assert_eq!(opened.names.book_title, Some(saved.title));
        assert_eq!(opened.names.number, "1");
    });
}

#[test]
fn a_new_subscriber_sees_the_current_state_at_once() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        let late = screen.watch();
        assert_eq!(*late.borrow(), state);
    });
}

#[test]
fn the_page_the_object_was_built_with_is_where_the_chapter_starts() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 3).await;
        let there = rig.reader.open(chapter(1), Some(2));
        assert_eq!(loaded(&settled(&there).await).start_page, 2);
        let past = rig.reader.open(chapter(1), Some(40));
        assert_eq!(
            loaded(&settled(&past).await).start_page,
            2,
            "held inside the chapter"
        );
    });
}

#[test]
fn a_text_and_a_document_chapter_report_their_content_type() {
    run(async {
        let rig = rig().await;
        let text = text_chapter(2, "markdown", "# Hi");
        let document = document_chapter(3, "epub", "v.epub");
        mount(&rig, 2, &text).await;
        mount(&rig, 3, &document).await;
        let first = rig.reader.open(chapter(2), None);
        assert_eq!(
            loaded(&settled(&first).await).content_type,
            ContentType::Text
        );
        let second = rig.reader.open(chapter(3), None);
        let state = settled(&second).await;
        assert_eq!(loaded(&state).content_type, ContentType::Document);
        assert!(loaded(&state).pages.is_empty());
    });
}

fn unfinished(number: u32, status: &str) -> serde_json::Value {
    recorded_with(
        "chapter-processing",
        &json!({"id": chapter(number).as_str(), "bookId": AKIRA, "title": null,
        "index": format!("{number}.00000"), "languageCode": "pt-BR", "contentType": "image",
        "scrapingStatus": status}),
    )
    .expect("recorded")
}

#[test]
fn a_chapter_the_server_has_not_finished_is_a_typed_state_and_retry_loads_it_again() {
    run(async {
        let rig = rig().await;
        serve_once(&rig, 4, &unfinished(4, "process")).await;
        mount(&rig, 5, &unfinished(5, "error")).await;
        let processing = rig.reader.open(chapter(4), None);
        assert_eq!(
            settled(&processing).await,
            Shown::NotReady(NotReady::Processing)
        );
        let failed = rig.reader.open(chapter(5), None);
        assert_eq!(settled(&failed).await, Shown::NotReady(NotReady::Failed));
        // The server finishes the chapter; Retry loads it again.
        let hold = mount_images_held(&rig, 4, 2).await;
        processing.retry();
        assert_eq!(processing.state(), Shown::Loading);
        drop(hold);
        assert_eq!(loaded(&settled(&processing).await).pages.len(), 2);
    });
}

#[test]
fn a_failure_reaches_the_state_as_a_typed_code() {
    run(async {
        let rig = rig().await;
        let route = format!("/chapters/{}", chapter(9).as_str());
        serve(&rig.api, &route, ResponseTemplate::new(404)).await;
        let screen = rig.reader.open(chapter(9), None);
        assert_eq!(settled(&screen).await, Shown::Failed(ErrorCode::NotFound));
    });
}

#[test]
fn offline_a_chapter_that_is_not_downloaded_does_not_open_and_the_page_cache_is_not_read() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        // The manifest and a page are cached from an earlier online read.
        let online = rig.reader.open(chapter(1), None);
        settled(&online).await;
        online.page(0).await.expect("page");
        let asked = page_requests(&rig.api).await;
        drop(online);
        let rig = rig.offline();
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(settled(&screen).await, Shown::Offline(Offline::default()));
        assert_eq!(asked, 1);
    });
}

#[test]
fn offline_with_nothing_cached_the_chapter_does_not_open() {
    run(async {
        let rig = rig().await;
        let rig = rig.offline();
        let screen = rig.reader.open(chapter(7), None);
        assert_eq!(settled(&screen).await, Shown::Offline(Offline::default()));
    });
}

#[test]
fn offline_a_cached_text_chapter_still_opens() {
    run(async {
        let rig = rig().await;
        let text = recorded_with(
            "chapter-text",
            &json!({"id": chapter(2).as_str(), "bookId": AKIRA, "title": "T",
            "index": "2.00000", "languageCode": "pt-BR", "contentType": "text", "content": "# Hi",
            "contentFormat": "markdown", "scrapingStatus": "ready"}),
        )
        .expect("recorded");
        mount(&rig, 2, &text).await;
        settled(&rig.reader.open(chapter(2), None)).await;
        let rig = rig.offline();
        let screen = rig.reader.open(chapter(2), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).content_type, ContentType::Text);
    });
}

#[test]
fn the_change_chapter_command_loads_another_chapter_in_the_same_object() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 3).await;
        let hold = mount_images_held(&rig, 2, 5).await;
        let screen = rig.reader.open(chapter(1), Some(2));
        assert_eq!(loaded(&settled(&screen).await).start_page, 2);
        screen.change_chapter(chapter(2));
        assert_eq!(screen.state(), Shown::Loading, "fresh state");
        drop(hold);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).chapter_id, chapter(2));
        assert_eq!(loaded(&state).start_page, 0);
        assert_eq!(loaded(&state).pages.len(), 5);
        // The pages are the new chapter's.
        assert!(screen.page(4).await.is_ok());
        assert_eq!(screen.page(5).await, Err(PageError::OutOfRange));
    });
}

#[test]
fn a_chapter_that_was_replaced_while_loading_does_not_publish() {
    run(async {
        let rig = rig().await;
        let slow = ResponseTemplate::new(200)
            .set_delay(Duration::from_secs(30))
            .set_body_json(super::common::image_chapter(1, 1));
        let route = format!("/chapters/{}", chapter(1).as_str());
        serve(&rig.api, &route, slow).await;
        mount_images(&rig, 2, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        request_arrived(&rig.api, &route, 1).await;
        screen.change_chapter(chapter(2));
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).chapter_id, chapter(2));
        // The first load is aborted, not left to answer 30 seconds later: what stays is the
        // live task of an open chapter.
        only_client_tasks_and(1).await;
        assert_eq!(loaded(&screen.state()).chapter_id, chapter(2));
        assert_eq!(page_requests(&rig.api).await, 0);
    });
}

#[test]
fn a_chapter_change_answers_a_page_in_flight_as_superseded_and_a_close_as_closed() {
    run(async {
        let rig = rig().await;
        let slow = ResponseTemplate::new(200)
            .set_delay(Duration::from_secs(5))
            .set_body_raw(super::common::PNG.to_vec(), "image/png");
        mount(&rig, 1, &super::common::image_chapter(1, 1)).await;
        mount_images(&rig, 2, 1).await;
        serve(&rig.api, "/pages/1-0.png", slow).await;
        let screen = Arc::new(rig.reader.open(chapter(1), None));
        settled(&screen).await;
        let asking = Arc::clone(&screen);
        let request = ask(asking, 0);
        request_arrived(&rig.api, "/pages/", 1).await;
        screen.change_chapter(chapter(2));
        assert_eq!(request.await.expect("joined"), Err(PageError::Superseded));
        settled(&screen).await;
        screen.close();
        assert_eq!(screen.page(0).await, Err(PageError::Closed));
    });
}

#[test]
fn closing_ends_the_session_and_every_command_after_it_does_nothing() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        mount_images(&rig, 2, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        let before = settled(&screen).await;
        screen.close();
        assert_eq!(screen.page(0).await, Err(PageError::Closed));
        screen.change_chapter(chapter(2));
        screen.retry();
        // A retry or a change would set `Loading` at once: the state is what it was.
        assert_eq!(screen.state(), before, "no load started");
        assert_eq!(page_requests(&rig.api).await, 0);
        screen.report_page_undecodable(0).await;
        screen.report_page_missing(0).await;
    });
}

#[test]
fn closing_while_loading_cancels_the_load() {
    run(async {
        let rig = rig().await;
        let slow = ResponseTemplate::new(200)
            .set_delay(Duration::from_secs(30))
            .set_body_json(super::common::image_chapter(1, 1));
        let route = format!("/chapters/{}", chapter(1).as_str());
        serve(&rig.api, &route, slow).await;
        let screen = rig.reader.open(chapter(1), None);
        request_arrived(&rig.api, &route, 1).await;
        screen.close();
        // The load and its connection are gone while the server still holds the answer.
        only_client_tasks_and(0).await;
        assert_eq!(screen.state(), Shown::Loading);
    });
}
