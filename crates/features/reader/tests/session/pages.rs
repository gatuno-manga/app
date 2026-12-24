//! A page request by position: the page cache, its retry rule and its reports.

use gatuno_reader::domain::PageError;
use gatuno_testkit::wiremock::ResponseTemplate;

use super::common::{
    PNG, chapter, image_chapter, mount, mount_images, page_requests, rig, run, serve, settled,
    unreachable,
};

fn ask(
    screen: std::sync::Arc<gatuno_reader::application::Screen>,
    position: u32,
) -> tokio::task::JoinHandle<Result<std::path::PathBuf, PageError>> {
    tokio::spawn(async move { screen.page(position).await })
}

fn is_png(file: &std::path::Path) -> bool {
    std::fs::read(file).is_ok_and(|bytes| bytes == PNG)
}

#[test]
fn an_online_page_is_fetched_into_the_page_cache_and_returned_as_a_file() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let file = screen.page(1).await.expect("page");
        assert!(is_png(&file));
        assert!(
            file.starts_with(rig.root.path().join("pages")),
            "inside the page cache"
        );
        assert_eq!(page_requests(&rig.api).await, 1);
        let again = screen.page(1).await.expect("page");
        assert_eq!(again, file);
        assert_eq!(page_requests(&rig.api).await, 1, "the second is a hit");
    });
}

#[test]
fn a_page_before_the_chapter_is_open_or_past_its_end_is_typed() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        assert_eq!(screen.page(0).await, Err(PageError::NotLoaded));
        settled(&screen).await;
        assert_eq!(screen.page(2).await, Err(PageError::OutOfRange));
    });
}

#[test]
fn the_page_cache_is_not_read_while_the_server_does_not_answer() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page(0).await.expect("cached while online");
        let asked = page_requests(&rig.api).await;
        unreachable(&rig);
        assert_eq!(
            screen.page(0).await,
            Err(PageError::Offline),
            "a cached page too"
        );
        assert_eq!(screen.page(1).await, Err(PageError::Offline));
        assert_eq!(page_requests(&rig.api).await, asked, "and nothing is asked");
    });
}

#[test]
fn a_page_that_is_not_an_image_is_a_typed_error_and_is_not_cached() {
    run(async {
        let rig = rig().await;
        mount(&rig, 1, &image_chapter(1, 1)).await;
        let text = ResponseTemplate::new(200).set_body_raw(b"<html>".to_vec(), "text/html");
        serve(&rig.api, "/pages/1-0.png", text).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        assert_eq!(screen.page(0).await, Err(PageError::NotAnImage));
        assert_eq!(screen.page(0).await, Err(PageError::NotAnImage));
        assert_eq!(page_requests(&rig.api).await, 2, "nothing was stored");
    });
}

#[test]
fn a_file_missing_at_decode_time_is_fetched_again_once() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let file = screen.page(0).await.expect("page");
        std::fs::remove_file(&file).expect("evicted from under the decoder");
        screen.report_page_missing(0).await;
        let again = screen.page(0).await.expect("fetched again");
        assert!(is_png(&again));
        assert_eq!(page_requests(&rig.api).await, 2, "once more, not in a loop");
    });
}

#[test]
fn an_undecodable_file_is_dropped_and_fetched_again() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        screen.page(0).await.expect("page");
        screen.report_page_undecodable(0);
        screen.page(0).await.expect("page");
        assert_eq!(page_requests(&rig.api).await, 2);
    });
}

#[test]
fn closing_cancels_a_page_request_in_flight() {
    run(async {
        let rig = rig().await;
        let slow = ResponseTemplate::new(200)
            .set_delay(std::time::Duration::from_secs(5))
            .set_body_raw(PNG.to_vec(), "image/png");
        mount(&rig, 1, &image_chapter(1, 1)).await;
        serve(&rig.api, "/pages/1-0.png", slow).await;
        let screen = std::sync::Arc::new(rig.reader.open(chapter(1), None));
        settled(&screen).await;
        let asking = std::sync::Arc::clone(&screen);
        let request = ask(asking, 0);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        screen.close();
        let answer = tokio::time::timeout(std::time::Duration::from_secs(2), request)
            .await
            .expect("answered at once")
            .expect("joined");
        assert_eq!(answer, Err(PageError::Closed));
    });
}
