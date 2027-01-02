//! The download actions over the real `downloads` crate (#464): the tap cycle, the selection, the
//! strip, the book options, the guest, offline, and a session that ends.

use std::sync::Arc;
use std::time::Duration;

use gatuno_book_details::adapters::{DownloadDesk, JoinChanges};
use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{
    Cause, Changes, Desk, Details, DownloadAll, Notice, Order as Given, Phase, Pick, Removal,
    Selected, State, Tap, Turn,
};
use gatuno_downloads::{
    ByteCount, Event, Failure, FileName, Finished, Progress, Queued, Request, Selection, Setting,
    State as DownloadState, Waiting,
};

use super::common::{
    Rig, Setup, akira, chapter, details_where, downloading, idle, in_phase, list_requests, loaded,
    queue, rig, rig_signed_in, rig_with, row, run, same, until,
};

const PAUSED: DownloadState = DownloadState::Paused;

fn tap(details: &Details, place: usize) -> Option<Tap> {
    row(details, place).tap
}

fn bytes(count: u64) -> ByteCount {
    ByteCount::new(count)
}

/// Starts chapter `number` and gives it one finished file of `size` bytes out of `planned`.
fn transfer(rig: &Rig, number: u32, (size, planned): (u64, u32)) {
    let target = chapter(number);
    let name = |each: u32| FileName::new(&format!("{each}.webp")).expect("name");
    let names = (1..=planned).map(name).collect();
    rig.downloads
        .report(&target, Event::Started)
        .expect("started");
    rig.downloads.plan(&target, names).expect("planned");
    let done = Finished {
        name: name(1),
        length: bytes(size),
    };
    let file = rig.file(number, "1.webp");
    std::fs::create_dir_all(file.parent().expect("parent")).expect("directory");
    let content = vec![0_u8; usize::try_from(size).expect("size")];
    std::fs::write(file, content).expect("written");
    rig.downloads.complete(&target, &done).expect("complete");
    let progress = Event::Advanced(Progress::new(1, planned));
    rig.downloads.report(&target, progress).expect("advanced");
}

/// Chapter `number`, queued, becomes done with `size` bytes.
fn finish(rig: &Rig, number: u32, size: u64) {
    transfer(rig, number, (size, 1));
    rig.downloads
        .report(&chapter(number), Event::Finished)
        .expect("finished");
}

fn fail(rig: &Rig, number: u32, reason: Failure) {
    rig.downloads
        .report(&chapter(number), Event::Stopped(reason))
        .expect("failed");
}

/// Loads the three chapters of the book.
async fn whole(screen: &Screen) -> Details {
    loaded(screen).await;
    screen.load_more();
    details_where(screen, |details| details.chapters.len() == 3).await
}

/// Asks for what the tap of the first row says, and gives the details once its state is `state`.
async fn tapped(screen: &Screen, state: DownloadState) -> Details {
    let State::Loaded(details) = screen.state() else {
        panic!("not loaded");
    };
    let Some(Tap::Ask(asked)) = tap(&details, 0) else {
        panic!("the tap asks for nothing");
    };
    screen.act_on_chapter(chapter(1), asked);
    details_where(screen, downloading(0, Some(state))).await
}

#[test]
fn a_tap_downloads_then_pauses_then_resumes() {
    run(tap_cycle_run());
}

async fn tap_cycle_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    same(
        tap(&loaded(&screen).await, 0),
        Some(Tap::Ask(Request::Download)),
    );
    let queued = tapped(&screen, DownloadState::QUEUED).await;
    same(tap(&queued, 0), Some(Tap::Ask(Request::Pause)));
    transfer(&rig, 1, (7, 2));
    let running = DownloadState::Running(Progress::new(1, 2));
    let details = details_where(&screen, downloading(0, Some(running))).await;
    same(tap(&details, 0), Some(Tap::Ask(Request::Pause)));
    let paused = tapped(&screen, PAUSED).await;
    same(tap(&paused, 0), Some(Tap::Ask(Request::Resume)));
    tapped(&screen, DownloadState::QUEUED).await;
    same(row(&loaded(&screen).await, 1).download, None);
}

#[test]
fn a_failed_chapter_opens_its_reason_and_is_tried_again() {
    run(failed_run());
}

/// Every reason a download fails for.
const REASONS: [Failure; 7] = [
    Failure::SignInAgain,
    Failure::StorageFull,
    Failure::NotFound,
    Failure::NoAccess,
    Failure::TimedOut,
    Failure::Server,
    Failure::Unknown,
];

async fn failed_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.act_on_chapter(chapter(1), Request::Download);
    details_where(&screen, downloading(0, Some(DownloadState::QUEUED))).await;
    fail(&rig, 1, Failure::Unknown);
    let failed = Some(DownloadState::Failed(Failure::Unknown));
    details_where(&screen, downloading(0, failed)).await;
    // One request a round: a second one could be carried out after the chapter failed again.
    for reason in REASONS {
        screen.act_on_chapter(chapter(1), Request::Retry);
        details_where(&screen, downloading(0, Some(DownloadState::QUEUED))).await;
        fail(&rig, 1, reason);
        let failed = Some(DownloadState::Failed(reason));
        let details = details_where(&screen, downloading(0, failed)).await;
        same(tap(&details, 0), Some(Tap::FailedOptions(reason)));
    }
}

#[test]
fn a_done_chapter_opens_its_size_and_is_deleted() {
    run(done_run());
}

async fn done_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    queue(&rig, &[1]).await;
    finish(&rig, 1, 4096);
    let done = details_where(&screen, downloading(0, Some(DownloadState::Done))).await;
    same(tap(&done, 0), Some(Tap::DoneOptions(bytes(4096))));
    screen.act_on_chapter(chapter(1), Request::Delete);
    let gone = details_where(&screen, downloading(0, None)).await;
    same(gone.shelf.strip, None);
    same(gone.shelf.removal, None);
}

#[test]
fn a_double_tap_asks_the_same_twice_and_never_the_opposite() {
    run(double_tap_run());
}

async fn double_tap_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.act_on_chapter(chapter(1), Request::Download);
    details_where(&screen, downloading(0, Some(DownloadState::QUEUED))).await;
    // The second tap was drawn before the first showed.
    screen.act_on_chapter(chapter(1), Request::Download);
    screen.act_on_chapter(chapter(2), Request::Download);
    let details = details_where(&screen, downloading(1, Some(DownloadState::QUEUED))).await;
    same(row(&details, 0).download, Some(DownloadState::QUEUED));
    same(details.shelf.notice, None);
}

#[test]
fn a_chapter_the_server_has_not_ready_has_no_indicator_and_is_not_picked() {
    run(processing_run());
}

async fn processing_run() {
    let rig = rig_with(Setup::Processing).await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(tap(&details, 1), None);
    same(row(&details, 1).pick, Pick::Unavailable);
    screen.start_selection(None);
    screen.select_all();
    let picked = |each: &Details| each.shelf.selected.is_some_and(|all| all.chapters > 0);
    let details = details_where(&screen, picked).await;
    same(row(&details, 1).pick, Pick::Unavailable);
    same(details.shelf.selected.map(|all| all.download), Some(1));
    screen.act_on_selection(Request::Download);
    details_where(&screen, downloading(0, Some(DownloadState::QUEUED))).await;
    same(rig.downloads.state(&chapter(2)), Ok(None));
}

#[test]
fn the_selection_counts_what_each_action_fits_and_acts_on_what_is_picked() {
    run(selection_run());
}

async fn selection_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    whole(&screen).await;
    queue(&rig, &[1, 2]).await;
    finish(&rig, 1, 100);
    // Outside the mode a toggle picks nothing.
    screen.toggle_selected(&chapter(1));
    screen.start_selection(Some(chapter(3)));
    screen.toggle_selected(&chapter(1));
    screen.toggle_selected(&chapter(2));
    // The count of the picked is there before what is known of their downloads is.
    details_where(&screen, |details| details.shelf.selected == Some(mixed())).await;
    screen.toggle_selected(&chapter(2));
    details_where(&screen, picking(2)).await;
    screen.act_on_selection(Request::Delete);
    // Chapter 1 loses its download, chapter 2 keeps its own, and the mode ends: in any order.
    details_where(&screen, |details| {
        details.shelf.selected.is_none()
            && downloading(0, None)(details)
            && downloading(1, Some(DownloadState::QUEUED))(details)
            && downloading(2, None)(details)
    })
    .await;
}

/// Details with `count` chapters picked.
fn picking(count: u32) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.shelf.selected.map(|all| all.chapters) == Some(count)
}

/// A chapter done, one queued and one with no download, all picked.
const fn mixed() -> Selected {
    Selected {
        chapters: 3,
        download: 1,
        pause: 1,
        resume: 0,
        retry: 0,
        removal: Some(Removal {
            chapters: 2,
            size: ByteCount::new(100),
        }),
    }
}

#[test]
fn an_action_with_none_picked_leaves_the_mode_on_and_a_clear_ends_it() {
    run(empty_selection_run());
}

async fn empty_selection_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.start_selection(None);
    screen.act_on_selection(Request::Download);
    let started = details_where(&screen, |details| details.shelf.selected.is_some()).await;
    same(started.shelf.selected, Some(Selected::default()));
    screen.clear_selection();
    details_where(&screen, |details| details.shelf.selected.is_none()).await;
}

#[test]
fn the_strip_counts_what_the_queue_counts_through_its_phases() {
    run(strip_run());
}

async fn strip_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    same(whole(&screen).await.shelf.strip, None);
    queue(&rig, &[1, 2, 3]).await;
    transfer(&rig, 1, (10, 4));
    let progress = |details: &Details| details.shelf.strip.is_some_and(|strip| strip.planned == 4);
    let strip = details_where(&screen, progress).await.shelf.strip;
    let strip = strip.expect("a strip");
    let summary = rig.downloads.summary(&akira()).expect("summary");
    same(strip.phase, Phase::Downloading { chapters: 3 });
    same(
        (strip.finished, strip.planned),
        (summary.progress.finished(), summary.progress.planned()),
    );
    // Only a chapter that is done counts as downloaded, with its bytes.
    same(
        (strip.done, strip.total, strip.size),
        (0, Some(3), bytes(0)),
    );
    same(strip.action, Some(Request::Pause));
    phases(&rig, &screen).await;
}

async fn phases(rig: &Rig, screen: &Screen) {
    screen.act_on_book(Request::Pause);
    let paused = details_where(screen, in_phase(Phase::Paused { chapters: 3 })).await;
    same(action(&paused), Some(Request::Resume));
    screen.act_on_book(Request::Resume);
    details_where(screen, in_phase(Phase::Downloading { chapters: 3 })).await;
    finish(rig, 1, 10);
    fail(rig, 2, Failure::StorageFull);
    fail(rig, 3, Failure::Server);
    let failed = details_where(screen, in_phase(Phase::Failed { chapters: 2 })).await;
    same(action(&failed), Some(Request::Retry));
    let strip = failed.shelf.strip.expect("a strip");
    same((strip.done, strip.size), (1, bytes(10)));
    screen.act_on_book(Request::Retry);
    details_where(screen, in_phase(Phase::Downloading { chapters: 2 })).await;
    finish(rig, 2, 20);
    finish(rig, 3, 30);
    let done = details_where(screen, in_phase(Phase::Done)).await;
    same(action(&done), None);
    let totals = rig.downloads.totals_of(&akira()).expect("totals");
    let strip = done.shelf.strip.expect("a strip");
    same((strip.done, strip.size), (totals.chapters, totals.size));
}

fn action(details: &Details) -> Option<Request> {
    details.shelf.strip.and_then(|strip| strip.action)
}

#[test]
fn held_chapters_say_what_holds_them() {
    run(held_run());
}

async fn held_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    queue(&rig, &[1, 2]).await;
    let block = |number, cause| {
        let event = Event::Blocked(cause);
        rig.downloads.report(&chapter(number), event).expect("held")
    };
    block(1, Waiting::UnmeteredNetwork);
    details_where(&screen, in_phase(Phase::Downloading { chapters: 2 })).await;
    block(2, Waiting::UnmeteredNetwork);
    details_where(
        &screen,
        in_phase(Phase::WaitingForUnmeteredNetwork { chapters: 2 }),
    )
    .await;
    block(2, Waiting::Connection);
    let held = details_where(
        &screen,
        in_phase(Phase::WaitingForConnection { chapters: 2 }),
    )
    .await;
    same(action(&held), Some(Request::Pause));
}

#[test]
fn download_all_queues_the_chapters_that_are_not_loaded_too() {
    run(download_all_run());
}

async fn download_all_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.chapters.len(), 2);
    same(details.shelf.download_all, DownloadAll::Available);
    queue(&rig, &[1]).await;
    screen.act_on_chapter(chapter(1), Request::Pause);
    details_where(&screen, downloading(0, Some(PAUSED))).await;
    screen.act_on_book(Request::Download);
    let all = details_where(&screen, in_phase(Phase::Downloading { chapters: 2 })).await;
    same(all.shelf.download_all, DownloadAll::Available);
    same(row(&all, 0).download, Some(PAUSED));
    let last = rig.downloads.state(&chapter(3));
    same(last, Ok(Some(DownloadState::QUEUED)));
}

#[test]
fn delete_all_takes_what_its_removal_says() {
    run(delete_all_run());
}

async fn delete_all_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    whole(&screen).await;
    queue(&rig, &[1, 2, 3]).await;
    finish(&rig, 1, 100);
    // A chapter that is not done has bytes on disk too.
    transfer(&rig, 2, (30, 3));
    let removal = Some(Removal {
        chapters: 3,
        size: bytes(130),
    });
    details_where(&screen, move |details| details.shelf.removal == removal).await;
    screen.act_on_book(Request::Delete);
    let gone = details_where(&screen, |details| details.shelf.removal.is_none()).await;
    same(gone.shelf.strip, None);
    same(rig.downloads.queue().map(|all| all.len()), Ok(0));
}

#[test]
fn a_chapter_that_cannot_be_queued_is_told_and_can_be_dismissed() {
    run(incomplete_run());
}

async fn incomplete_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.act_on_chapter(chapter(9), Request::Download);
    let told = Some(Notice::Incomplete { chapters: 1 });
    details_where(&screen, move |details| details.shelf.notice == told).await;
    screen.dismiss_notice();
    details_where(&screen, |details| details.shelf.notice.is_none()).await;
}

#[test]
fn the_automatic_download_is_of_the_book_and_follows_a_change_from_elsewhere() {
    run(automatic_run());
}

async fn automatic_run() {
    let rig = rig_signed_in().await;
    let screen = rig.details.open(akira());
    same(loaded(&screen).await.shelf.automatic, Setting::Disabled);
    let enabled = |details: &Details| details.shelf.automatic == Setting::Enabled;
    let disabled = |details: &Details| details.shelf.automatic == Setting::Disabled;
    screen.set_automatic(Setting::Enabled);
    details_where(&screen, enabled).await;
    same(rig.automatic.setting(&akira()), Ok(Setting::Enabled));
    rig.automatic
        .set(&akira(), Setting::Disabled)
        .await
        .expect("set");
    let details = details_where(&screen, disabled).await;
    same(details.shelf.strip, None);
}

#[test]
fn a_guest_downloads_and_is_asked_to_sign_in_for_the_automatic_download() {
    run(guest_run());
}

async fn guest_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.act_on_chapter(chapter(1), Request::Download);
    let queued = details_where(&screen, downloading(0, Some(DownloadState::QUEUED))).await;
    same(queued.shelf.notice, None);
    screen.set_automatic(Setting::Enabled);
    let asked = |details: &Details| details.shelf.notice == Some(Notice::SignInNeeded);
    same(
        details_where(&screen, asked).await.shelf.automatic,
        Setting::Disabled,
    );
    same(rig.automatic.setting(&akira()), Ok(Setting::Disabled));
}

#[test]
fn offline_a_chapter_is_queued_and_waits_and_the_whole_book_needs_the_server() {
    run(offline_run());
}

async fn offline_run() {
    let rig = rig().await;
    loaded(&rig.details.open(akira())).await;
    let rig = rig.offline();
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.shelf.download_all, DownloadAll::NeedsServer);
    screen.act_on_chapter(chapter(1), Request::Download);
    let held = DownloadState::Queued(Queued::Waiting(Waiting::Connection));
    let waiting = details_where(&screen, downloading(0, Some(held))).await;
    same(
        waiting.shelf.strip.map(|strip| strip.phase),
        Some(Phase::WaitingForConnection { chapters: 1 }),
    );
    refused_and_deleted(&rig, &screen).await;
}

async fn refused_and_deleted(rig: &Rig, screen: &Screen) {
    let before = list_requests(&rig.api).await;
    screen.act_on_book(Request::Download);
    let told = |details: &Details| details.shelf.notice == Some(Notice::ServerNeeded);
    details_where(screen, told).await;
    same(list_requests(&rig.api).await, before);
    same(rig.downloads.state(&chapter(3)), Ok(None));
    // What needs only this device still works.
    screen.act_on_chapter(chapter(1), Request::Delete);
    details_where(screen, downloading(0, None)).await;
}

#[test]
fn after_a_sign_out_nothing_of_the_user_is_done_to_the_downloads_of_the_guest() {
    run(sign_out_run());
}

async fn sign_out_run() {
    let rig = rig_signed_in().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let desk = desk_of(&rig);
    let scope = desk.scope();
    let _detached = rig.session.detach();
    until(&screen, |state| matches!(state, State::Failed(_))).await;
    loaded(&rig.details.open(akira())).await;
    queue(&rig, &[1]).await;
    // Ordered before the sign-out, and reached after it.
    let whole = Selection::Book(akira());
    let late = Given {
        intent: desk.begin((Request::Delete, &whole), &akira()),
        scope,
        asked: Request::Delete,
        target: whole,
    };
    same(desk.apply(late).await, 0);
    screen.act_on_chapter(chapter(1), Request::Delete);
    screen.act_on_book(Request::Delete);
    idle().await;
    let left = rig.downloads.state(&chapter(1));
    same(left, Ok(Some(DownloadState::QUEUED)));
}

fn desk_of(rig: &Rig) -> DownloadDesk {
    DownloadDesk {
        downloads: Arc::clone(&rig.downloads),
        automatic: Arc::clone(&rig.automatic),
        session: Arc::clone(&rig.session),
        http: Arc::clone(&rig.http),
    }
}

#[test]
fn a_change_that_is_taken_back_at_once_still_wakes_the_screen() {
    run(taken_back_run());
}

/// A join between the two would show what is not there any more.
async fn taken_back_run() {
    let rig = rig_signed_in().await;
    loaded(&rig.details.open(akira())).await;
    let mut wake = changes_of(&rig).watch(&akira());
    queue(&rig, &[1]).await;
    let selection = Selection::Book(akira());
    let deleted = rig.downloads.apply(Request::Delete, &selection).await;
    same(deleted.map(|done| done.changed), Ok(1));
    same(wake.changed().await, Some(Cause::Changed));
    set_twice(&rig).await;
    same(wake.changed().await, Some(Cause::Changed));
}

async fn set_twice(rig: &Rig) {
    for setting in [Setting::Enabled, Setting::Disabled] {
        let done = rig.automatic.set(&akira(), setting).await;
        done.expect("set");
    }
}

fn changes_of(rig: &Rig) -> JoinChanges {
    JoinChanges {
        progress: Arc::clone(&rig.progress),
        downloads: Arc::clone(&rig.downloads),
        automatic: Arc::clone(&rig.automatic),
        session: Arc::clone(&rig.session),
        http: Arc::clone(&rig.http),
    }
}

#[test]
fn a_change_of_the_automatic_download_ordered_before_a_sign_out_is_not_made() {
    run(late_turn_run());
}

async fn late_turn_run() {
    let rig = rig_signed_in().await;
    let desk = desk_of(&rig);
    let late = Turn {
        scope: desk.scope(),
        book: akira(),
        setting: Setting::Enabled,
    };
    let _detached = rig.session.detach();
    same(desk.set_automatic(late).await, Ok(()));
    same(rig.automatic.setting(&akira()), Ok(Setting::Disabled));
}

#[test]
fn a_chapter_that_lost_its_file_is_shown_as_paused_and_not_as_done() {
    run(lost_file_run());
}

async fn lost_file_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    queue(&rig, &[1, 2]).await;
    finish(&rig, 1, 100);
    finish(&rig, 2, 50);
    details_where(&screen, in_phase(Phase::Done)).await;
    screen.close();
    std::fs::remove_file(rig.file(1, "1.webp")).expect("lost");
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(tap(&details, 0), Some(Tap::Ask(Request::Resume)));
    let strip = details.shelf.strip.expect("a strip");
    same((strip.done, strip.size), (1, bytes(50)));
    same(strip.phase, Phase::Paused { chapters: 1 });
}

#[test]
fn a_list_shorter_than_the_book_is_queued_and_told() {
    run(cut_short_run());
}

async fn cut_short_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    rig.lists_only(&[1, 2], Duration::ZERO).await;
    screen.act_on_book(Request::Download);
    let cut = Notice::ListCutShort {
        listed: 2,
        total: 3,
    };
    let told = move |details: &Details| details.shelf.notice == Some(cut);
    details_where(&screen, told).await;
    details_where(&screen, in_phase(Phase::Downloading { chapters: 2 })).await;
}

#[test]
fn download_all_leaves_out_a_chapter_that_is_not_ready_and_says_nothing_of_it() {
    run(unready_run());
}

async fn unready_run() {
    let rig = rig_with(Setup::Processing).await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.act_on_book(Request::Download);
    let all = details_where(&screen, in_phase(Phase::Downloading { chapters: 2 })).await;
    same(all.shelf.notice, None);
    same(rig.downloads.state(&chapter(2)), Ok(None));
}

const SLOW: Duration = Duration::from_millis(400);

/// "Download all" on a server that takes [`SLOW`] to list, from a screen that is closed then.
async fn asked_and_closed(rig: &Rig) {
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    rig.lists_only(&[1, 2, 3], SLOW).await;
    let before = list_requests(&rig.api).await;
    screen.act_on_book(Request::Download);
    while list_requests(&rig.api).await == before {
        tokio::task::yield_now().await;
    }
}

async fn nothing_is_queued(rig: &Rig) {
    tokio::time::sleep(SLOW.saturating_mul(3)).await;
    same(rig.downloads.queue().map(|all| all.len()), Ok(0));
}

#[test]
fn delete_all_from_another_screen_stops_the_list_of_the_first() {
    run(async {
        let rig = rig().await;
        asked_and_closed(&rig).await;
        let again = rig.details.open(akira());
        until(&again, |state| matches!(state, State::Loaded(_))).await;
        again.act_on_book(Request::Delete);
        nothing_is_queued(&rig).await;
    });
}

#[test]
fn the_cancel_of_the_notification_stops_the_list_of_a_closed_screen() {
    run(async {
        let rig = rig().await;
        asked_and_closed(&rig).await;
        rig.downloads.pause_active().await.expect("paused");
        nothing_is_queued(&rig).await;
    });
}

#[test]
fn a_list_nobody_stopped_is_queued_after_the_screen_closed() {
    run(async {
        let rig = rig().await;
        asked_and_closed(&rig).await;
        tokio::time::sleep(SLOW.saturating_mul(3)).await;
        same(rig.downloads.queue().map(|all| all.len()), Ok(3));
    });
}

#[test]
fn a_download_of_the_book_waits_for_the_delete_another_screen_is_carrying_out() {
    run(after_the_delete_run());
}

async fn after_the_delete_run() {
    let rig = rig_signed_in().await;
    loaded(&rig.details.open(akira())).await;
    queue(&rig, &[1, 2]).await;
    let desk = desk_of(&rig);
    let whole = Selection::Book(akira());
    // The other screen has read what it is to delete, and deletes nothing yet.
    let deleting = desk.begin((Request::Delete, &whole), &akira());
    let there = Selection::Chapters(vec![chapter(1), chapter(2)]);
    let given = |asked, intent| Given {
        intent,
        scope: desk.scope(),
        asked,
        target: there.clone(),
    };
    let again = desk.begin((Request::Download, &whole), &akira());
    let (later, desk_of_later) = (given(Request::Download, again), desk.clone());
    let mut queueing = tokio::spawn(async move { desk_of_later.apply(later).await });
    let early = tokio::time::timeout(Duration::from_millis(200), &mut queueing).await;
    assert!(early.is_err(), "queued before the delete was carried out");
    same(desk.apply(given(Request::Delete, deleting)).await, 0);
    same(queueing.await.expect("joined"), 0);
    let left = rig.downloads.recorded(&akira());
    same(left, Ok(vec![chapter(1), chapter(2)]));
}
