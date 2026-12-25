//! The offline read (`BOOK-O7`): the cache answers, says so, and never passes for the whole
//! list; a book never opened is the typed offline failure.

use gatuno_book_details::domain::{Failure, Paging, Primary, Reading, Source, State};
use gatuno_content::Order;

use super::common::{akira, chapter, details_where, loaded, rig, run, same, save, until};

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
fn an_offline_descending_list_does_not_guess_the_first_chapter() {
    run(offline_descending_run());
}

async fn offline_descending_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.close();
    let rig = rig.offline();
    let screen = rig.details.open(akira());
    screen.set_order(Order::Desc);
    let details = details_where(&screen, |each| each.order == Order::Desc).await;
    let details = if details.paging == Paging::Loading {
        loaded(&screen).await
    } else {
        details
    };
    same(details.primary, Primary::Unavailable);
}
