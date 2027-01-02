//! The join of the three domains: the book, the chapters, their read state and their download
//! state, and what keeps it true while the screen is open.

use gatuno_book_details::domain::{Openable, Paging, Reading, Source, State};
use gatuno_content::{BookType, ChapterKind, Order, Origin, Unfinished};
use gatuno_downloads::{Event, Progress as Transfer, State as Download};

use super::common::{
    Setup, akira, chapter, details_where, downloading, idle, ids, list_requests, loaded,
    only_client_tasks, queue, reads, rig, rig_with, run, same, save,
};
use super::fakes::{Stage, plain, play};

#[test]
fn a_guest_opens_the_book_with_its_fields_and_the_first_page_of_chapters() {
    run(a_guest_opens_run());
}

async fn a_guest_opens_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    header(&details.book);
    same(details.book_source, Source::Server);
    same(details.chapters_source, Some(Source::Server));
    same(details.order, Order::Asc);
    same(details.paging, Paging::More);
    same(ids(&details), vec![chapter(1), chapter(2)]);
}

#[test]
fn a_screen_just_opened_is_loading() {
    play(async {
        // One thread: no task of the screen ran yet.
        let screen = Stage::new(Origin::Server, &[plain(1)]).open();
        same(screen.state(), State::Loading);
    });
}

#[test]
fn a_chapter_row_carries_its_kind_and_starts_unread_and_not_downloaded() {
    run(a_row_run());
}

async fn a_row_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let first = details.chapters.first().expect("row");
    same(first.kind, ChapterKind::Image);
    same(first.reading, Reading::Unread);
    same(first.open_at, 0);
    same(first.download, None);
    same(first.openable, Openable::Ready);
}

#[test]
fn a_chapter_the_server_has_not_finished_is_not_openable() {
    run(not_openable_run());
}

async fn not_openable_run() {
    let rig = rig_with(Setup::Processing).await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let rows: Vec<Openable> = details.chapters.iter().map(|row| row.openable).collect();
    let processing = Openable::NotReady(Unfinished::Processing);
    same(rows, vec![Openable::Ready, processing]);
}

#[test]
fn a_save_of_the_reader_updates_the_chapter_of_an_open_state() {
    run(a_save_run());
}

async fn a_save_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let before = list_requests(&rig.api).await;
    save(&rig, 1, (2, 10));
    let started = details_where(&screen, reads(0, Reading::Started { page: 2 })).await;
    same(started.chapters.first().map(|row| row.open_at), Some(2));
    save(&rig, 1, (9, 10));
    let finished = details_where(&screen, reads(0, Reading::Completed { page: 9 })).await;
    same(finished.chapters.first().map(|row| row.open_at), Some(0));
    save(&rig, 1, (3, 10));
    let again = details_where(&screen, reads(0, Reading::Completed { page: 3 })).await;
    same(again.chapters.first().map(|row| row.open_at), Some(3));
    same(list_requests(&rig.api).await, before);
}

#[test]
fn a_download_that_progresses_updates_its_chapter_without_a_refetch() {
    run(a_download_run());
}

async fn a_download_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let before = list_requests(&rig.api).await;
    queue(&rig, &[2]).await;
    details_where(&screen, downloading(1, Some(Download::QUEUED))).await;
    let half = Transfer::new(1, 4);
    rig.downloads
        .report(&chapter(2), Event::Started)
        .expect("started");
    rig.downloads
        .report(&chapter(2), Event::Advanced(half))
        .expect("advanced");
    let running = downloading(1, Some(Download::Running(half)));
    let details = details_where(&screen, running).await;
    same(details.chapters.first().and_then(|row| row.download), None);
    same(list_requests(&rig.api).await, before);
}

#[test]
fn a_closed_object_updates_no_more_and_its_watches_end() {
    run(a_closed_run());
}

async fn a_closed_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.close();
    let seen = screen.state();
    save(&rig, 1, (2, 10));
    queue(&rig, &[1]).await;
    screen.load_more();
    screen.retry();
    idle().await;
    same(screen.state(), seen);
    only_client_tasks().await;
}

fn header(book: &gatuno_book_details::domain::BookInfo) {
    same(book.title.as_str(), "Akira");
    same(book.description.as_deref(), Some("About Akira"));
    same(
        book.cover.as_deref(),
        Some("https://cdn.example/akira.webp"),
    );
    same(book.book_type, Some(BookType::Manga));
    same(book.publication_year, Some(1988));
    same(book.chapter_count, Some(3));
    let names = |list: &[gatuno_content::Named]| -> Vec<String> {
        list.iter().map(|each| each.name.clone()).collect()
    };
    same(names(&book.authors), vec!["Otomo".to_owned()]);
    same(names(&book.tags), vec!["Action".to_owned()]);
}
