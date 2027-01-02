//! What the screen looks up for the primary action, and when it asks again: over scripted ports,
//! so that failures, the cache and the order of events are the test's.

use std::sync::Arc;
use std::sync::mpsc::channel;
use std::time::Duration;

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{Cause, Openable, Paging, Primary, Source, State};
use gatuno_content::{ContentError, Order, Origin, Unfinished};
use gatuno_core::{Ask, ErrorCode};

use super::common::{chapter, idle, loaded, run, same};
use super::fakes::{
    Call, Reply, Stage, followed, go_on, plain, play, processing, text, with_store_held,
};

#[test]
fn a_book_in_two_languages_goes_on_in_the_language_of_the_completed_chapter() {
    play(languages_run());
}

async fn languages_run() {
    let list = [
        text(11, 1.0, "en"),
        text(1, 1.0, "pt-BR"),
        text(12, 2.0, "en"),
        text(2, 2.0, "pt-BR"),
        text(3, 3.0, "pt-BR"),
    ];
    let stage = Stage::new(Origin::Server, &list);
    let screen = stage.open();
    stage.complete(1);
    same(stage.action(&screen).await, go_on(2));
    same(stage.calls(), vec![Call::List(Order::Asc)]);
    stage.reply(12, Reply::Says(followed(12, None)));
    stage.complete(12);
    same(stage.action(&screen).await, Primary::Finished);
    same(stage.calls(), vec![Call::Chapter(chapter(12))]);
}

#[test]
fn a_cached_list_with_a_gap_does_not_offer_the_next_row() {
    play(gap_run());
}

async fn gap_run() {
    let stage = Stage::new(Origin::Cache, &[plain(1), plain(5)]);
    let screen = stage.open();
    stage.complete(1);
    same(stage.action(&screen).await, Primary::Unavailable);
    stage.cache(followed(1, Some(2)));
    stage.cache(plain(2));
    stage.wake(Cause::Changed);
    same(stage.action(&screen).await, go_on(2));
}

#[test]
fn a_cached_last_chapter_goes_on_when_the_server_has_a_new_one() {
    play(new_release_run());
}

async fn new_release_run() {
    let stage = Stage::new(Origin::Cache, &[plain(3)]);
    stage.cache(followed(3, None));
    let screen = stage.open();
    stage.complete(3);
    same(stage.action(&screen).await, Primary::Unavailable);
    stage.reply(3, Reply::Says(followed(3, Some(4))));
    stage.reply(4, Reply::Says(followed(4, None)));
    stage.wake(Cause::Reconnected);
    same(stage.action(&screen).await, go_on(4));
}

#[test]
fn a_stale_cached_neighbour_is_corrected_by_the_server() {
    play(stale_neighbour_run());
}

async fn stale_neighbour_run() {
    let stage = Stage::new(Origin::Cache, &[plain(1), plain(3)]);
    stage.cache(followed(1, Some(3)));
    stage.cache(plain(3));
    let screen = stage.open();
    stage.complete(1);
    same(stage.action(&screen).await, go_on(3));
    stage.reply(1, Reply::Says(followed(1, Some(2))));
    stage.reply(2, Reply::Says(followed(2, Some(3))));
    stage.wake(Cause::Reconnected);
    same(stage.action(&screen).await, go_on(2));
}

#[test]
fn a_next_chapter_found_by_a_lookup_that_cannot_be_opened_is_not_offered() {
    play(unopenable_run());
}

async fn unopenable_run() {
    let stage = Stage::new(Origin::Cache, &[plain(1), plain(2)]);
    stage.reply(1, Reply::Says(followed(1, Some(2))));
    stage.reply(2, Reply::Says(processing(followed(2, None))));
    let screen = stage.open();
    stage.complete(1);
    let details = stage.settle(&screen).await;
    same(details.primary, Primary::Unavailable);
    let row = details.chapters.get(1).expect("row");
    same(row.openable, Openable::NotReady(Unfinished::Processing));
}

#[test]
fn a_failed_lookup_is_asked_again_on_retry_and_not_at_every_change() {
    play(retry_run());
}

async fn retry_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    stage.reply(7, Reply::Fails);
    let screen = stage.open();
    stage.complete(7);
    same(stage.action(&screen).await, Primary::Unavailable);
    let asked = vec![Call::List(Order::Asc), Call::Chapter(chapter(7))];
    same(stage.calls(), asked);
    stage.reply(7, Reply::Says(followed(7, None)));
    stage.wake(Cause::Changed);
    same(stage.action(&screen).await, Primary::Unavailable);
    same(stage.calls(), vec![]);
    screen.retry();
    same(stage.action(&screen).await, Primary::Finished);
    same(stage.calls(), vec![Call::Chapter(chapter(7))]);
}

#[test]
fn a_failed_lookup_is_asked_again_when_the_server_answers_again() {
    play(reconnect_run());
}

async fn reconnect_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    let screen = stage.open();
    stage.complete(7);
    same(stage.action(&screen).await, Primary::Unavailable);
    stage.reply(7, Reply::Says(followed(7, None)));
    stage.wake(Cause::Reconnected);
    same(stage.action(&screen).await, Primary::Finished);
}

#[test]
fn saved_chapters_are_renewed_once_when_the_server_answers_again() {
    play(renewed_run());
}

async fn renewed_run() {
    let stage = Stage::new(Origin::Cache, &[plain(1)]);
    let screen = stage.open();
    let saved = stage.settle(&screen).await;
    same(saved.chapters_source, Some(Source::Cache));
    same(stage.calls(), vec![Call::List(Order::Asc); 2]);
    // It said it was back and is not: the saved chapters stay.
    stage.wake(Cause::Reconnected);
    let still = stage.settle(&screen).await;
    same((still.chapters.len(), still.paging), (1, Paging::Cached));
    stage.calls();
    stage.list(Origin::Server, &[plain(1), plain(2)]);
    stage.wake(Cause::Reconnected);
    let fresh = stage.settle(&screen).await;
    same(fresh.chapters_source, Some(Source::Server));
    same((fresh.chapters.len(), fresh.paging), (2, Paging::End));
    stage.calls();
    stage.wake(Cause::Reconnected);
    stage.settle(&screen).await;
    same(stage.calls(), vec![]);
}

/// Three pages of one chapter each, the first two loaded, and what the server makes of the third.
async fn two_pages_loaded(silence: ContentError) -> (Stage, Screen) {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    stage.later(&[vec![plain(2)], vec![plain(3)]]);
    let screen = stage.open();
    stage.settle(&screen).await;
    screen.load_more();
    let two = stage.settle(&screen).await;
    same((two.chapters.len(), two.paging), (2, Paging::More));
    stage.later_pages_fail(Some(silence));
    screen.load_more();
    let kept = stage.settle(&screen).await;
    same(kept.chapters.len(), 2);
    same(kept.chapters_source, Some(Source::Server));
    assert!(
        matches!(kept.paging, Paging::Failed(_)),
        "{:?}",
        kept.paging
    );
    stage.later_pages_fail(None);
    stage.calls();
    stage.asks();
    (stage, screen)
}

/// The third page alone was asked for, and joined the two that stayed.
async fn whole(stage: &Stage, screen: &Screen) {
    let whole = stage.settle(screen).await;
    same((whole.chapters.len(), whole.paging), (3, Paging::End));
    same(stage.calls(), vec![Call::List(Order::Asc)]);
    same(stage.asks(), vec![Ask::ServerOnly]);
}

const TIMED_OUT: ContentError = ContentError::Failed(ErrorCode::Transient);

#[test]
fn a_page_without_the_server_keeps_the_place_and_is_repeated_alone_on_a_reconnect() {
    play(reconnected_pages_run());
}

async fn reconnected_pages_run() {
    for silence in [ContentError::Offline, TIMED_OUT] {
        let (stage, screen) = two_pages_loaded(silence).await;
        stage.wake(Cause::Reconnected);
        whole(&stage, &screen).await;
    }
}

#[test]
fn a_page_without_the_server_is_repeated_alone_by_retry() {
    play(retried_pages_run());
}

async fn retried_pages_run() {
    for silence in [ContentError::Offline, TIMED_OUT] {
        let (stage, screen) = two_pages_loaded(silence).await;
        screen.retry();
        whole(&stage, &screen).await;
    }
}

#[test]
fn a_saved_book_is_renewed_without_touching_the_pages_of_the_server() {
    play(saved_book_run());
}

async fn saved_book_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    stage.later(&[vec![plain(2)]]);
    stage.book_from(Origin::Cache);
    let screen = stage.open();
    stage.settle(&screen).await;
    screen.load_more();
    let saved = stage.settle(&screen).await;
    same(
        (saved.book_source, saved.chapters.len()),
        (Source::Cache, 2),
    );
    stage.calls();
    stage.book_from(Origin::Server);
    stage.wake(Cause::Reconnected);
    let fresh = stage.settle(&screen).await;
    same(
        (fresh.book_source, fresh.chapters.len()),
        (Source::Server, 2),
    );
    same(stage.calls(), vec![]);
}

#[test]
fn retry_asks_the_server_and_the_first_load_takes_what_is_saved() {
    play(asks_run());
}

async fn asks_run() {
    let stage = Stage::new(Origin::Cache, &[plain(1)]);
    let screen = stage.open();
    stage.settle(&screen).await;
    same(stage.asks(), vec![Ask::Saved; 3]);
    screen.retry();
    stage.settle(&screen).await;
    let first = stage.asks().first().copied();
    same(first, Some(Ask::Server));
}

#[test]
fn a_lookup_that_times_out_is_asked_again_once_for_each_time_the_server_comes_back() {
    play(times_out_run());
}

async fn times_out_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    stage.reply(1, Reply::TimesOut);
    let screen = stage.open();
    stage.complete(1);
    stage.settle(&screen).await;
    let asked = vec![Call::List(Order::Asc), Call::Chapter(chapter(1))];
    same(stage.calls(), asked);
    for _ in 0..5 {
        stage.wake(Cause::Changed);
        stage.settle(&screen).await;
    }
    same(stage.calls(), vec![]);
    stage.wake(Cause::Reconnected);
    stage.settle(&screen).await;
    same(stage.calls(), vec![Call::Chapter(chapter(1))]);
    screen.retry();
    stage.settle(&screen).await;
    same(stage.calls(), vec![Call::Chapter(chapter(1))]);
}

#[test]
fn a_list_the_server_calls_whole_too_early_is_not_finished() {
    play(early_end_run());
}

async fn early_end_run() {
    let stage = Stage::new(Origin::Server, &[plain(1), plain(2)]);
    stage.reply(2, Reply::Says(followed(2, Some(3))));
    stage.reply(3, Reply::Says(followed(3, None)));
    let screen = stage.open();
    stage.complete(2);
    let details = stage.settle(&screen).await;
    same(details.paging, Paging::End);
    same(details.primary, go_on(3));
}

#[test]
fn retry_finds_a_chapter_released_after_the_list_was_loaded() {
    play(released_run());
}

async fn released_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    stage.reply(1, Reply::Says(followed(1, None)));
    let screen = stage.open();
    stage.complete(1);
    same(stage.action(&screen).await, Primary::Finished);
    stage.reply(1, Reply::Says(followed(1, Some(2))));
    stage.reply(2, Reply::Says(followed(2, None)));
    screen.retry();
    same(stage.action(&screen).await, go_on(2));
}

#[test]
fn a_save_during_a_lookup_looks_up_the_new_chapter_though_the_state_stays_equal() {
    play(save_during_run());
}

async fn save_during_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    stage.reply(7, Reply::Hangs);
    stage.reply(8, Reply::Says(followed(8, None)));
    let screen = stage.open();
    stage.complete(7);
    let before = stage.settle(&screen).await;
    same(before.primary, Primary::Unavailable);
    // Neither chapter is listed: only what is wanted changes.
    stage.complete(8);
    same(stage.action(&screen).await, Primary::Finished);
}

#[test]
fn an_offline_descending_list_does_not_guess_the_first_chapter_until_the_server_answers() {
    play(offline_descending_run());
}

async fn offline_descending_run() {
    let stage = Stage::new(Origin::Cache, &[plain(4), plain(5)]);
    let screen = stage.open();
    screen.set_order(Order::Desc);
    let details = stage.settle(&screen).await;
    same(details.paging, Paging::Cached);
    same(details.primary, Primary::Unavailable);
    same(
        stage.calls(),
        vec![Call::List(Order::Desc), Call::List(Order::Asc)],
    );
    stage.list(Origin::Server, &[plain(1), plain(4), plain(5)]);
    stage.wake(Cause::Reconnected);
    let first = Primary::Start {
        chapter: chapter(1),
    };
    same(stage.action(&screen).await, first);
}

#[test]
fn the_next_chapter_stays_while_the_other_order_loads_without_it() {
    play(turned_run(Reply::Hangs));
}

#[test]
fn the_next_chapter_stays_when_the_other_order_cannot_look_it_up() {
    play(turned_run(Reply::Offline));
}

async fn turned_run(lookup: Reply) {
    let stage = Stage::new(Origin::Server, &[plain(1), plain(2)]);
    stage.reply(1, lookup);
    let screen = stage.open();
    stage.complete(1);
    same(stage.action(&screen).await, go_on(2));
    // The first page from the end holds neither.
    stage.list(Origin::Server, &[plain(8), plain(9)]);
    screen.set_order(Order::Desc);
    let details = stage.settle(&screen).await;
    same(details.primary, go_on(2));
    same(details.primary_number, Some(2.0));
}

#[test]
fn the_server_still_changes_the_next_chapter_after_the_order_is_turned() {
    play(turned_and_deleted_run());
}

async fn turned_and_deleted_run() {
    let stage = Stage::new(Origin::Server, &[plain(1), plain(2)]);
    let screen = stage.open();
    stage.complete(1);
    same(stage.action(&screen).await, go_on(2));
    // Chapter 2 was deleted since.
    stage.reply(1, Reply::Says(followed(1, Some(3))));
    stage.reply(3, Reply::Says(followed(3, None)));
    stage.list(Origin::Server, &[plain(8), plain(9)]);
    screen.set_order(Order::Desc);
    same(stage.action(&screen).await, go_on(3));
}

#[test]
fn a_screen_closed_at_once_loads_nothing() {
    play(closed_run());
}

async fn closed_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    let screen = stage.open();
    screen.close();
    screen.retry();
    screen.set_order(Order::Desc);
    idle().await;
    same(stage.calls(), vec![]);
}

#[test]
fn a_command_and_the_close_never_wait_for_a_store() {
    run(held_store_run());
}

async fn held_store_run() {
    let stage = Stage::new(Origin::Server, &[plain(1)]);
    let screen = Arc::new(stage.open());
    loaded(&screen).await;
    let commands = Arc::clone(&screen);
    let (done, finished) = channel();
    // The join is woken with the store held, so it waits for it while the commands run.
    let returned = with_store_held(&stage, || {
        stage.wake(Cause::Changed);
        std::thread::sleep(Duration::from_millis(50));
        std::thread::spawn(move || done.send(command_all(&commands)));
        finished.recv_timeout(Duration::from_secs(5))
    });
    assert!(returned.is_ok(), "a command waited for the store");
}

fn command_all(screen: &Screen) -> State {
    screen.load_more();
    screen.set_order(Order::Desc);
    screen.retry();
    screen.close();
    screen.state()
}
