//! What the commands ask of the downloads, over scripted ports.
//!
//! The whole list on its way while something else is asked for, the last value of the automatic
//! download, and that no command waits for a store.

use std::sync::mpsc::channel;
use std::time::Duration;

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{Cause, DownloadAll, Link, Notice, Pick, State};
use gatuno_content::{Order, Origin};
use gatuno_core::ErrorCode;
use gatuno_downloads::{DownloadError, Request, Selection, Setting, State as DownloadState};

use super::common::{akira, chapter, idle, loaded, row, run, same};
use super::desk::these;
use super::fakes::{Stage, plain, play};

/// A book of three chapters on the server, two of them loaded.
async fn stage() -> (Stage, Screen) {
    let stage = Stage::new(Origin::Server, &[plain(1), plain(2)]);
    stage.later(&[vec![plain(3)]]);
    stage.desk.list(&[1, 2, 3]);
    let screen = stage.open();
    stage.settle(&screen).await;
    (stage, screen)
}

async fn download_all(stage: &Stage, screen: &Screen) -> DownloadAll {
    stage.settle(screen).await.shelf.download_all
}

#[test]
fn a_chapter_deleted_while_the_whole_book_is_listed_is_not_queued_again() {
    play(async {
        let (stage, screen) = stage().await;
        stage.desk.hold_lists();
        screen.act_on_book(Request::Download);
        same(download_all(&stage, &screen).await, DownloadAll::Listing);
        screen.act_on_chapter(chapter(2), Request::Delete);
        idle().await;
        same(stage.desk.orders(), vec![(Request::Delete, these(&[2]))]);
        stage.desk.let_lists_go();
        same(download_all(&stage, &screen).await, DownloadAll::Available);
        same(
            stage.desk.orders(),
            vec![(Request::Download, these(&[1, 3]))],
        );
    });
}

#[test]
fn to_pause_or_delete_all_is_to_stop_asking_for_all() {
    play(stopped_run(Request::Pause));
    play(stopped_run(Request::Delete));
}

async fn stopped_run(asked: Request) {
    let (stage, screen) = stage().await;
    stage.desk.hold_lists();
    screen.act_on_book(Request::Download);
    idle().await;
    screen.act_on_book(asked);
    same(download_all(&stage, &screen).await, DownloadAll::Available);
    stage.desk.let_lists_go();
    idle().await;
    let only = vec![(asked, Selection::Book(akira()))];
    same(stage.desk.orders(), only);
}

#[test]
fn another_screen_of_the_book_stops_the_list_the_first_one_asked_for() {
    play(two_screens_run(Request::Delete));
    play(two_screens_run(Request::Pause));
}

async fn two_screens_run(asked: Request) {
    let (stage, first) = stage().await;
    stage.desk.hold_lists();
    first.act_on_book(Request::Download);
    idle().await;
    drop(first);
    let again = stage.beside(&[plain(1), plain(2)]);
    let second = again.open();
    again.settle(&second).await;
    second.act_on_book(asked);
    idle().await;
    stage.desk.let_lists_go();
    idle().await;
    let only = vec![(asked, Selection::Book(akira()))];
    same(stage.desk.orders(), only);
}

#[test]
fn an_action_that_fits_none_of_the_picked_chapters_does_nothing_and_keeps_them() {
    play(async {
        let (stage, screen) = stage().await;
        stage.desk.hold(1, (DownloadState::Paused, 5));
        stage.wake(Cause::Changed);
        idle().await;
        screen.start_selection(Some(chapter(1)));
        screen.act_on_selection(Request::Download);
        screen.act_on_selection(Request::Pause);
        screen.act_on_selection(Request::Retry);
        let selected = stage.settle(&screen).await.shelf.selected;
        same(selected.map(|all| all.chapters), Some(1));
        same(stage.desk.orders(), Vec::new());
        screen.toggle_selected(&chapter(2));
        screen.act_on_selection(Request::Resume);
        same(stage.settle(&screen).await.shelf.selected, None);
        same(stage.desk.orders(), vec![(Request::Resume, these(&[1]))]);
    });
}

#[test]
fn asking_for_the_whole_book_twice_lists_it_once() {
    play(async {
        let (stage, screen) = stage().await;
        stage.desk.hold_lists();
        screen.act_on_book(Request::Download);
        screen.act_on_book(Request::Download);
        idle().await;
        screen.act_on_book(Request::Download);
        stage.desk.let_lists_go();
        idle().await;
        same(stage.desk.lists(), 1);
        same(stage.desk.orders().len(), 1);
    });
}

#[test]
fn what_was_asked_for_before_the_screen_closed_is_carried_out() {
    play(async {
        let (stage, screen) = stage().await;
        stage.desk.hold_lists();
        screen.act_on_book(Request::Download);
        screen.act_on_chapter(chapter(1), Request::Pause);
        drop(screen);
        stage.desk.let_lists_go();
        idle().await;
        same(
            stage.desk.orders(),
            vec![
                (Request::Pause, these(&[1])),
                (Request::Download, these(&[1, 2, 3])),
            ],
        );
        let left = tokio::runtime::Handle::current()
            .metrics()
            .num_alive_tasks();
        same(left, 0);
    });
}

#[test]
fn a_closed_screen_takes_no_action() {
    play(async {
        let (stage, screen) = stage().await;
        screen.start_selection(Some(chapter(1)));
        screen.close();
        screen.act_on_chapter(chapter(1), Request::Download);
        screen.act_on_selection(Request::Download);
        screen.act_on_book(Request::Download);
        screen.set_automatic(Setting::Enabled);
        idle().await;
        same(stage.desk.orders(), Vec::new());
        same(stage.desk.lists(), 0);
        same(stage.desk.setting(), Setting::Disabled);
    });
}

#[test]
fn the_whole_book_is_not_asked_for_offline_and_says_why() {
    play(async {
        let (stage, screen) = stage().await;
        stage.desk.connect(Link::Offline);
        screen.act_on_book(Request::Download);
        let shelf = stage.settle(&screen).await.shelf;
        same(shelf.download_all, DownloadAll::NeedsServer);
        same(shelf.notice, Some(Notice::ServerNeeded));
        same(stage.desk.lists(), 0);
        screen.dismiss_notice();
        same(stage.settle(&screen).await.shelf.notice, None);
    });
}

#[test]
fn a_list_the_server_does_not_give_queues_nothing_and_says_why() {
    let code = ErrorCode::ServerError;
    play(refused_run(
        DownloadError::NeedsConnection,
        Notice::ServerNeeded,
    ));
    play(refused_run(
        DownloadError::Catalog(code),
        Notice::Failed(code),
    ));
}

async fn refused_run(error: DownloadError, notice: Notice) {
    let (stage, screen) = stage().await;
    stage.desk.list_fails(error);
    screen.act_on_book(Request::Download);
    let shelf = stage.settle(&screen).await.shelf;
    same(shelf.notice, Some(notice));
    same(shelf.download_all, DownloadAll::Available);
    same(stage.desk.orders(), Vec::new());
    screen.act_on_chapter(chapter(1), Request::Download);
    same(stage.settle(&screen).await.shelf.notice, None);
}

#[test]
fn the_last_value_of_the_automatic_download_stays() {
    play(async {
        let (stage, screen) = stage().await;
        stage.desk.hold_turns();
        screen.set_automatic(Setting::Enabled);
        idle().await;
        same(stage.desk.setting(), Setting::Enabled);
        // Turning it on still asks the server what exists, and does not hold this back.
        screen.set_automatic(Setting::Disabled);
        idle().await;
        same(stage.desk.setting(), Setting::Disabled);
        screen.set_automatic(Setting::Enabled);
        screen.set_automatic(Setting::Disabled);
        idle().await;
        same(stage.desk.setting(), Setting::Disabled);
        // One that never started must not let the one before it go on.
        screen.set_automatic(Setting::Enabled);
        idle().await;
        screen.set_automatic(Setting::Disabled);
        screen.set_automatic(Setting::Enabled);
        screen.set_automatic(Setting::Disabled);
        idle().await;
        same(stage.desk.setting(), Setting::Disabled);
    });
}

#[test]
fn a_guest_is_asked_to_sign_in_for_the_automatic_download_only() {
    play(async {
        let stage = Stage::new(Origin::Server, &[plain(1)]);
        stage.desk.as_guest();
        let screen = stage.open();
        stage.settle(&screen).await;
        screen.set_automatic(Setting::Enabled);
        let shelf = stage.settle(&screen).await.shelf;
        same(shelf.notice, Some(Notice::SignInNeeded));
        same(stage.desk.setting(), Setting::Disabled);
        screen.act_on_chapter(chapter(1), Request::Download);
        same(stage.settle(&screen).await.shelf.notice, None);
        same(stage.desk.orders(), vec![(Request::Download, these(&[1]))]);
    });
}

#[test]
fn the_picks_stay_while_the_list_is_read_again_in_the_other_order() {
    play(async {
        let (stage, screen) = stage().await;
        screen.start_selection(None);
        screen.select_all();
        screen.set_order(Order::Desc);
        let details = stage.settle(&screen).await;
        same(details.order, Order::Desc);
        same(row(&details, 0).pick, Pick::Picked);
        screen.load_more();
        let details = stage.settle(&screen).await;
        let picks: Vec<Pick> = details.chapters.iter().map(|each| each.pick).collect();
        // The one that was not loaded when all were picked is not picked.
        same(picks, vec![Pick::Picked, Pick::Picked, Pick::Unpicked]);
    });
}

#[test]
fn no_command_waits_for_the_store_of_the_downloads() {
    run(held_store_run());
}

async fn held_store_run() {
    let stage = Stage::new(Origin::Server, &[plain(1), plain(2)]);
    stage.desk.hold(1, (DownloadState::Paused, 5));
    let screen = stage.open();
    loaded(&screen).await;
    let (done, answered) = channel();
    // The join is woken with the store held, so it waits for it while the commands run.
    let returned = stage.desk.with_store_held(|| {
        stage.wake(Cause::Changed);
        std::thread::sleep(Duration::from_millis(50));
        std::thread::spawn(move || done.send(command_all(&screen)));
        answered.recv_timeout(Duration::from_secs(5))
    });
    assert!(returned.is_ok(), "a command waited for the store");
}

fn command_all(screen: &Screen) -> State {
    screen.start_selection(Some(chapter(1)));
    screen.toggle_selected(&chapter(2));
    screen.select_all();
    screen.act_on_selection(Request::Resume);
    screen.clear_selection();
    screen.act_on_chapter(chapter(1), Request::Delete);
    screen.act_on_book(Request::Download);
    screen.act_on_book(Request::Pause);
    screen.set_automatic(Setting::Enabled);
    screen.dismiss_notice();
    screen.close();
    screen.state()
}
