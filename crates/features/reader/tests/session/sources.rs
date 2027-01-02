//! The source order: the downloaded copy first, the online path else (`READ-O1`).

use gatuno_core::ErrorCode;
use gatuno_downloads::{Availability, Reading};
use gatuno_reader::domain::{ContentType, PageError, Source, State as Shown};
use gatuno_testkit::wiremock::ResponseTemplate;
use std::path::PathBuf;
use std::sync::Arc;

use super::common::{
    AKIRA, PNG, Rig, chapter, download, mount_images, page_requests, rig, run, serve, settled,
    unreachable,
};

fn loaded(state: &Shown) -> &gatuno_reader::domain::Loaded {
    match state {
        Shown::Loaded(found) => found,
        other => panic!("the chapter did not open: {other:?}"),
    }
}

#[test]
fn a_downloaded_chapter_opens_from_disk_with_the_server_answering() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let files = download(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Downloaded);
        assert_eq!(loaded(&state).content_type, ContentType::Image);
        assert_eq!(loaded(&state).pages.len(), 2);
        assert_eq!(
            screen.page(1).await.expect("page"),
            files.get(1).cloned().expect("file")
        );
        assert_eq!(
            page_requests(&rig.api).await,
            0,
            "no page came from the server"
        );
        assert_eq!(
            std::fs::read(files.first().expect("file")).expect("bytes"),
            PNG
        );
    });
}

#[test]
fn a_downloaded_chapter_opens_with_the_server_not_answering() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        download(&rig, 1, 2).await;
        unreachable(&rig);
        let screen = rig.reader.open(chapter(1), Some(1));
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Downloaded);
        assert_eq!(loaded(&state).start_page, 1);
        let book = gatuno_core::BookId::new(AKIRA).expect("id");
        let saved = rig.content.book(&book).expect("store").expect("cached");
        assert_eq!(loaded(&state).names.book_title, Some(saved.title));
        assert!(screen.page(0).await.is_ok());
        assert_eq!(page_requests(&rig.api).await, 0);
    });
}

#[test]
fn a_downloaded_chapter_opens_after_the_account_lost_access_to_it() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        download(&rig, 1, 2).await;
        rig.api.reset().await.expect("reset");
        let route = format!("/chapters/{}", chapter(1).as_str());
        serve(&rig.api, &route, ResponseTemplate::new(403)).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Downloaded);
        assert!(screen.page(0).await.is_ok());
    });
}

#[test]
fn a_chapter_read_before_is_no_access_once_the_server_refuses_it() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let first = settled(&rig.reader.open(chapter(1), None)).await;
        assert_eq!(loaded(&first).source, Source::Online);
        rig.api.reset().await.expect("reset");
        let route = format!("/chapters/{}", chapter(1).as_str());
        serve(&rig.api, &route, ResponseTemplate::new(403)).await;
        let state = settled(&rig.reader.open(chapter(1), None)).await;
        assert_eq!(state, Shown::Failed(ErrorCode::NoAccess));
    });
}

#[test]
fn a_broken_download_falls_back_to_the_online_path_and_is_paused() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let files = download(&rig, 1, 2).await;
        std::fs::remove_file(files.first().expect("file")).expect("deleted");
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Online);
        let page = screen.page(0).await.expect("page");
        assert!(!files.contains(&page), "from the page cache");
        assert_eq!(page_requests(&rig.api).await, 1);
        let reading = Reading::build(Arc::clone(&rig.downloads), Arc::clone(&rig.content));
        let availability = reading.availability(&chapter(1)).expect("availability");
        assert_eq!(
            availability,
            Availability::NotDownloaded,
            "paused, no longer done"
        );
    });
}

#[test]
fn a_downloaded_page_reported_undecodable_sends_the_session_online() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let files = download(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        let served = screen.page(0).await.expect("page");
        assert!(files.contains(&served), "from the download");
        screen.report_page_undecodable(0).await;
        let page = screen.page(0).await.expect("read online");
        assert!(!files.contains(&page), "from the page cache");
        assert_eq!(page_requests(&rig.api).await, 1);
    });
}

#[test]
fn a_file_lost_after_the_chapter_opened_sends_the_session_online() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let files = download(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        settled(&screen).await;
        assert!(screen.page(0).await.is_ok());
        std::fs::remove_file(files.get(1).expect("file")).expect("deleted");
        let page = screen.page(1).await.expect("read online");
        assert!(!files.contains(&page));
        assert_eq!(page_requests(&rig.api).await, 1);
        // Page 0 is online from now on too: the download is paused.
        let first = screen.page(0).await.expect("page");
        assert!(!files.contains(&first));
        assert_eq!(page_requests(&rig.api).await, 2);
    });
}

#[test]
fn a_chapter_that_is_not_downloaded_is_read_online_even_when_the_server_is_slow_to_answer() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 1).await;
        let screen = rig.reader.open(chapter(1), None);
        let state = settled(&screen).await;
        assert_eq!(loaded(&state).source, Source::Online);
        assert_eq!(screen.page(1).await, Err(PageError::OutOfRange));
    });
}

/// The server replaces the pages of chapter 1, and the cache has its answer.
async fn replaced(rig: &Rig, count: u32) {
    rig.api.reset().await.expect("reset");
    mount_images(rig, 1, count).await;
    let fetched = rig.content.chapter_manifest(&chapter(1)).await;
    fetched.expect("the server's answer");
}

/// The chapter opens as the two downloaded pages.
async fn opens_the_copy(rig: &Rig, files: &[PathBuf]) {
    let screen = rig.reader.open(chapter(1), None);
    let state = settled(&screen).await;
    assert_eq!(loaded(&state).source, Source::Downloaded);
    assert_eq!(loaded(&state).pages.len(), 2);
    assert_eq!(screen.page(1).await.ok().as_ref(), files.get(1));
    assert_eq!(screen.page(2).await, Err(PageError::OutOfRange));
}

#[test]
fn a_downloaded_copy_keeps_its_pages_online_and_offline_after_a_replacement() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let files = download(&rig, 1, 2).await;
        settled(&rig.reader.open(chapter(1), None)).await;
        replaced(&rig, 5).await;
        opens_the_copy(&rig, &files).await;
        unreachable(&rig);
        opens_the_copy(&rig, &files).await;
        assert_eq!(page_requests(&rig.api).await, 0);
    });
}

/// A saved image manifest says what to fetch and the pages need the server (decision 53), also
/// when it is there and refuses (#973).
#[test]
fn a_saved_image_chapter_of_a_throttled_server_is_the_error_and_not_opened() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        settled(&rig.reader.open(chapter(1), None)).await;
        rig.api.reset().await.expect("reset");
        let route = format!("/chapters/{}", chapter(1).as_str());
        let refusal = ResponseTemplate::new(429).insert_header("Retry-After", "60");
        serve(&rig.api, &route, refusal).await;
        let state = settled(&rig.reader.open(chapter(1), None)).await;
        assert_eq!(state, Shown::Failed(ErrorCode::TooManyRequests));
    });
}
