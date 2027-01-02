//! `READ-O5` and `READ-C28`: the neighbours of the open chapter, and the source kept live.

use std::time::Duration;

use gatuno_content::{ChapterQuery, Order};
use gatuno_core::{BookId, ChapterId};
use gatuno_reader::application::Screen;
use gatuno_reader::domain::{ChapterName, Loaded, Neighbour, Source, State as Shown};
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::{Value, json};

use super::common::{
    AKIRA, Rig, chapter, download, image_chapter, mount, mount_images, rig, run, serve, serve_once,
    settled, unreachable,
};
use gatuno_http::Reachability;

/// Chapter `number` with the links the server would send; none is left out.
fn linked(number: u32, previous: Option<u32>, next: Option<u32>) -> Value {
    let mut body = image_chapter(number, 2);
    body["previous"] = previous.map_or(Value::Null, |each| json!(chapter(each).as_str()));
    body["next"] = next.map_or(Value::Null, |each| json!(chapter(each).as_str()));
    body
}

async fn mount_linked(rig: &Rig, number: u32, links: (Option<u32>, Option<u32>)) {
    mount(rig, number, &linked(number, links.0, links.1)).await;
    for position in 0..2 {
        super::common::serve_page(&rig.api, &format!("{number}-{position}.png")).await;
    }
}

async fn until_loaded(screen: &Screen, wanted: impl Fn(&Loaded) -> bool + Send + Sync) -> Loaded {
    let mut states = screen.watch();
    let found = tokio::time::timeout(
        Duration::from_secs(10),
        states.wait_for(|state| matches!(state, Shown::Loaded(each) if wanted(each))),
    )
    .await
    .expect("the state comes")
    .expect("the screen is alive");
    match &*found {
        Shown::Loaded(each) => each.clone(),
        other => panic!("not loaded: {other:?}"),
    }
}

/// The opened chapter of a state.
fn loaded_of(state: Shown) -> Loaded {
    match state {
        Shown::Loaded(found) => found,
        other => panic!("not loaded: {other:?}"),
    }
}

fn available(number: u32) -> Neighbour {
    Neighbour::Available(chapter(number))
}

fn not_downloaded(number: u32) -> Neighbour {
    Neighbour::NotDownloaded(chapter(number))
}

#[test]
fn online_every_neighbour_that_exists_is_available_and_the_missing_one_is_none() {
    run(async {
        let rig = rig().await;
        mount_linked(&rig, 1, (None, Some(2))).await;
        mount_linked(&rig, 2, (Some(1), Some(3))).await;
        let first = rig.reader.open(chapter(1), None);
        let opened = until_loaded(&first, |_| true).await;
        assert_eq!(opened.neighbours.previous, Neighbour::None);
        assert_eq!(opened.neighbours.next, available(2));
        let middle = rig.reader.open(chapter(2), None);
        let opened = until_loaded(&middle, |_| true).await;
        assert_eq!(opened.neighbours.previous, available(1));
        assert_eq!(opened.neighbours.next, available(3));
    });
}

#[test]
fn offline_a_neighbour_is_available_only_when_it_is_downloaded_and_it_follows_the_server() {
    run(async {
        let rig = rig().await;
        mount_linked(&rig, 1, (None, Some(2))).await;
        mount_linked(&rig, 2, (Some(1), Some(3))).await;
        mount_linked(&rig, 3, (Some(2), None)).await;
        download(&rig, 1, 2).await;
        download(&rig, 2, 2).await;
        let screen = rig.reader.open(chapter(2), None);
        until_loaded(&screen, |_| true).await;
        unreachable(&rig);
        let offline = until_loaded(&screen, |each| each.neighbours.next != available(3)).await;
        assert_eq!(offline.neighbours.previous, available(1), "downloaded");
        assert_eq!(offline.neighbours.next, not_downloaded(3));
        assert_eq!(offline.source, Source::Downloaded);
        rig.http.set_reachability(Reachability::Reachable);
        let back = until_loaded(&screen, |each| each.neighbours.next == available(3)).await;
        assert_eq!(back.neighbours.previous, available(1));
    });
}

#[test]
fn a_downloaded_chapter_gets_its_links_from_the_server_when_it_opens() {
    run(async {
        let rig = rig().await;
        serve_once(&rig, 2, &linked(2, Some(1), Some(3))).await;
        download(&rig, 2, 2).await;
        mount_linked(&rig, 2, (Some(1), Some(4))).await;
        let screen = rig.reader.open(chapter(2), None);
        let refreshed = until_loaded(&screen, |each| each.neighbours.next == available(4)).await;
        assert_eq!(refreshed.source, Source::Downloaded);
        assert_eq!(refreshed.neighbours.previous, available(1));
    });
}

#[test]
fn a_downloaded_chapter_opened_offline_keeps_the_links_it_was_stored_with() {
    run(async {
        let rig = rig().await;
        mount_linked(&rig, 2, (Some(1), Some(3))).await;
        download(&rig, 2, 2).await;
        let rig = rig.offline();
        let screen = rig.reader.open(chapter(2), None);
        let opened = loaded_of(settled(&screen).await);
        assert_eq!(opened.neighbours.previous, not_downloaded(1));
        assert_eq!(opened.neighbours.next, not_downloaded(3));
    });
}

/// A chapter of the saved list; the third has no title.
fn listed(number: u32) -> Value {
    let title = (number != 3).then(|| format!("Saved {number}"));
    json!({
        "id": chapter(number).as_str(),
        "title": title,
        "index": number.saturating_add(10),
        "languageCode": "pt-BR",
        "contentType": "image",
        "scrapingStatus": "ready",
    })
}

/// The chapter list of the book as the book page saves it, after a first open saved the book.
async fn save_chapter_list(rig: &Rig) {
    let chapters: Vec<_> = (1..=4).map(listed).collect();
    let list = json!({"data": chapters, "nextCursor": null, "hasNextPage": false});
    let route = format!("/books/{AKIRA}/chapters");
    serve(
        &rig.api,
        &route,
        ResponseTemplate::new(200).set_body_json(list),
    )
    .await;
    let query = ChapterQuery {
        book: BookId::new(AKIRA).expect("id"),
        cursor: None,
        limit: 200,
        order: Order::Asc,
        language_code: None,
    };
    rig.content.chapters(&query).await.expect("the list");
}

fn named(number: u32, title: Option<&str>) -> ChapterName {
    ChapterName {
        chapter_id: chapter(number),
        title: title.map(str::to_owned),
        number: number.saturating_add(10).to_string(),
    }
}

#[test]
fn the_next_chapter_is_named_from_the_saved_list_and_only_from_it() {
    run(async {
        let rig = rig().await;
        mount_linked(&rig, 1, (None, Some(2))).await;
        mount_linked(&rig, 2, (Some(1), Some(3))).await;
        let before = rig.reader.open(chapter(1), None);
        assert_eq!(until_loaded(&before, |_| true).await.names.next, None);
        save_chapter_list(&rig).await;
        let first = rig.reader.open(chapter(1), None);
        let opened = until_loaded(&first, |_| true).await;
        assert_eq!(opened.names.next, Some(named(2, Some("Saved 2"))));
        let second = rig.reader.open(chapter(2), None);
        let opened = until_loaded(&second, |_| true).await;
        assert_eq!(opened.names.next, Some(named(3, None)));
    });
}

#[test]
fn the_name_follows_the_links_the_server_gives_a_downloaded_chapter() {
    run(async {
        let rig = rig().await;
        serve_once(&rig, 2, &linked(2, Some(1), Some(3))).await;
        download(&rig, 2, 2).await;
        save_chapter_list(&rig).await;
        mount_linked(&rig, 2, (Some(1), Some(4))).await;
        let screen = rig.reader.open(chapter(2), None);
        let refreshed = until_loaded(&screen, |each| each.neighbours.next == available(4)).await;
        assert_eq!(refreshed.names.next, Some(named(4, Some("Saved 4"))));
    });
}

#[test]
fn the_source_follows_a_download_that_breaks() {
    run(async {
        let rig = rig().await;
        mount_images(&rig, 1, 2).await;
        let files = download(&rig, 1, 2).await;
        let screen = rig.reader.open(chapter(1), None);
        let opened = until_loaded(&screen, |_| true).await;
        assert_eq!(opened.source, Source::Downloaded);
        std::fs::remove_file(files.first().expect("file")).expect("removed");
        screen.page(0).await.expect("read online from then on");
        let moved = until_loaded(&screen, |each| each.source == Source::Online).await;
        assert_eq!(moved.source, Source::Online);
    });
}

#[test]
fn a_neighbour_id_is_the_chapter_of_the_link() {
    let five: ChapterId = chapter(5);
    assert_eq!(available(5).chapter(), Some(&five));
    assert_eq!(Neighbour::None.chapter(), None);
}
