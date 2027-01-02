//! The primary action (`BOOK-C13`): start at the real first chapter, continue at the saved page,
//! or at the chapter after a completed one. It never offers a chapter that is not the right one.

use std::sync::Arc;

use gatuno_book_details::adapters::JoinChanges;
use gatuno_book_details::domain::{Cause, Changes as _, Paging, Primary};
use gatuno_content::Order;
use gatuno_http::Reachability;

use super::common::{
    Setup, acting, akira, chapter, details_where, idle, ids, loaded, paged, rig, rig_with, run,
    same, save, serve_manifest,
};

#[test]
fn with_no_progress_the_action_starts_at_the_first_chapter() {
    run(start_run());
}

async fn start_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let expected = Primary::Start {
        chapter: chapter(1),
    };
    same(details.primary, expected);
}

#[test]
fn a_descending_list_starts_at_the_first_chapter_and_never_at_the_highest_loaded() {
    run(descending_run());
}

async fn descending_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    screen.set_order(Order::Desc);
    let details = details_where(&screen, |each| each.order == Order::Desc).await;
    let highest = Primary::Start {
        chapter: chapter(3),
    };
    assert_ne!(details.primary, highest);
    let details = details_where(&screen, paged(Paging::More)).await;
    same(ids(&details), vec![chapter(3), chapter(2)]);
    let first = Primary::Start {
        chapter: chapter(1),
    };
    details_where(&screen, acting(first)).await;
}

#[test]
fn a_first_chapter_that_is_not_openable_is_not_replaced_by_the_next() {
    run(first_not_openable_run());
}

async fn first_not_openable_run() {
    let rig = rig_with(Setup::FirstProcessing).await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.primary, Primary::Unavailable);
}

#[test]
fn a_chapter_being_read_is_continued_at_its_saved_page() {
    run(continue_run());
}

async fn continue_run() {
    let rig = rig().await;
    save(&rig, 1, (2, 10));
    save(&rig, 2, (3, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 3,
    };
    same(details.primary, expected);
}

#[test]
fn a_chapter_being_read_that_cannot_be_opened_is_not_offered() {
    run(unopenable_run());
}

async fn unopenable_run() {
    let rig = rig_with(Setup::Processing).await;
    save(&rig, 2, (3, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.primary, Primary::Unavailable);
}

#[test]
fn a_completed_chapter_continues_with_the_next_one_at_its_first_page() {
    run(completed_run());
}

async fn completed_run() {
    let rig = rig().await;
    save(&rig, 1, (9, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 0,
    };
    same(details.primary, expected);
}

#[test]
fn a_part_read_next_chapter_is_continued_at_its_page() {
    run(part_read_next_run());
}

async fn part_read_next_run() {
    let rig = rig().await;
    save(&rig, 2, (6, 10));
    save(&rig, 1, (9, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 6,
    };
    same(details.primary, expected);
}

#[test]
fn a_completed_chapter_whose_next_is_unknown_offers_nothing_and_never_itself() {
    run(unknown_next_run());
}

async fn unknown_next_run() {
    let rig = rig().await;
    save(&rig, 2, (9, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.paging, Paging::More);
    same(details.primary, Primary::Unavailable);
    idle().await;
    same(loaded(&screen).await.primary, Primary::Unavailable);
}

#[test]
fn the_next_chapter_is_looked_up_on_the_server_when_the_list_does_not_hold_it() {
    run(looked_up_run());
}

async fn looked_up_run() {
    let rig = rig().await;
    serve_manifest(&rig.api, 2, Some(3)).await;
    serve_manifest(&rig.api, 3, None).await;
    save(&rig, 2, (9, 10));
    let screen = rig.details.open(akira());
    let first = loaded(&screen).await;
    assert_ne!(
        first.primary,
        Primary::Continue {
            chapter: chapter(2),
            page: 0
        }
    );
    let moves = Primary::Continue {
        chapter: chapter(3),
        page: 0,
    };
    details_where(&screen, acting(moves)).await;
}

#[test]
fn a_completed_last_chapter_is_finished_not_offered_again() {
    run(finished_run());
}

async fn finished_run() {
    let rig = rig().await;
    serve_manifest(&rig.api, 3, None).await;
    save(&rig, 3, (9, 10));
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    details_where(&screen, acting(Primary::Finished)).await;
}

#[test]
fn a_completed_chapter_followed_by_one_that_cannot_be_opened_offers_nothing() {
    run(next_unopenable_run());
}

async fn next_unopenable_run() {
    let rig = rig_with(Setup::Processing).await;
    save(&rig, 1, (9, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.primary, Primary::Unavailable);
}

#[test]
fn a_save_moves_the_action_of_an_open_state() {
    run(moves_run());
}

async fn moves_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    save(&rig, 2, (4, 10));
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 4,
    };
    details_where(&screen, acting(expected)).await;
}

#[test]
fn the_client_answering_again_is_a_reconnection() {
    run(reconnected_run());
}

async fn reconnected_run() {
    let rig = rig().await;
    let changes = JoinChanges {
        automatic: Arc::clone(&rig.automatic),
        progress: Arc::clone(&rig.progress),
        downloads: Arc::clone(&rig.downloads),
        session: Arc::clone(&rig.session),
        http: Arc::clone(&rig.http),
    };
    let mut wake = changes.watch(&akira());
    rig.http.set_reachability(Reachability::Unreachable);
    same(wake.changed().await, Some(Cause::Changed));
    rig.http.set_reachability(Reachability::Reachable);
    same(wake.changed().await, Some(Cause::Reconnected));
}
