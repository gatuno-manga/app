//! The offline read (`BOOK-O7`): the cache answers, says so, and never passes for the whole
//! list; a book never opened is the typed offline failure.

use gatuno_book_details::domain::{Cause, Failure, Paging, Reading, Source, State};
use gatuno_content::Origin;
use gatuno_core::Ask;

use super::common::{akira, chapter, details_where, loaded, rig, run, same, save, until};
use super::fakes::{Stage, plain, play};

#[test]
fn a_book_opened_before_reads_from_the_cache_and_says_so() {
    run(cached_run());
}

async fn cached_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.close();
    let rig = rig.offline();
    save(&rig, 1, (2, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.book_source, Source::Cache);
    same(details.chapters_source, Some(Source::Cache));
    assert_ne!(
        details.paging,
        Paging::End,
        "a cached list is never the whole list"
    );
    same(details.book.title.as_str(), "Akira");
    let first = details.chapters.first().expect("row");
    same(first.chapter_id.clone(), chapter(1));
    same(first.reading, Reading::Started { page: 2 });
}

#[test]
fn a_book_never_opened_and_unreachable_is_the_offline_failure() {
    run(never_opened_run());
}

async fn never_opened_run() {
    let rig = rig().await.offline();
    let screen = rig.details.open(akira());
    let failed = until(&screen, |state| matches!(state, State::Failed(_))).await;
    same(failed, State::Failed(Failure::Offline));
}

#[test]
fn a_book_on_a_server_that_says_nothing_reads_from_the_cache_until_it_is_back() {
    run(silent_run());
}

async fn silent_run() {
    let rig = rig().await;
    loaded(&rig.details.open(akira())).await;
    let mut rig = rig.on_a_silent_server();
    let screen = rig.details.open(akira());
    let saved = loaded(&screen).await;
    same(saved.book_source, Source::Cache);
    same(saved.chapters_source, Some(Source::Cache));
    rig.comes_back().await;
    let fresh = details_where(&screen, |each| each.chapters_source == Some(Source::Server)).await;
    same(fresh.book_source, Source::Server);
}

/// A throttled server (#973): the saved book and list, which are not offline ones.
#[test]
fn a_throttled_server_gives_the_saved_book_marked_as_limited_until_it_comes_back() {
    play(limited_run());
}

async fn limited_run() {
    let stage = Stage::new(Origin::Limited, &[plain(1)]);
    stage.book_from(Origin::Limited);
    let screen = stage.open();
    let saved = stage.settle(&screen).await;
    same(saved.book_source, Source::Limited);
    same(saved.chapters_source, Some(Source::Limited));
    same(saved.paging, Paging::Cached);
    stage.asks();
    stage.book_from(Origin::Server);
    stage.list(Origin::Server, &[plain(1), plain(2)]);
    stage.wake(Cause::Reconnected);
    let fresh = stage.settle(&screen).await;
    same(fresh.book_source, Source::Server);
    same(fresh.chapters_source, Some(Source::Server));
    // The book and then the list, from the server and nothing else.
    assert!(
        stage
            .asks()
            .starts_with(&[Ask::ServerOnly, Ask::ServerOnly])
    );
}
