//! The rules that decide whether a conflict may overwrite what the server or this device has.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "common/api.rs"]
pub mod api;
#[path = "common/steps.rs"]
pub mod steps;
#[path = "common/world.rs"]
pub mod world;

use std::sync::Mutex;
use std::time::Duration;

use api::{Api, Failure, Row};
use common::{ADA, BOB, chapter, image, user};
use gatuno_core::{ChapterId, ErrorCode};
use gatuno_progress::{
    BatchAnswer, ChapterProgress, Completion, Elsewhere, Held, HttpSync, MarkOutcome, Opening,
    PullAnswer, PushAnswer, Scope, SyncError, SyncFuture, SyncServer,
};
use gatuno_testkit::block_on;
use gatuno_testkit::time::{sleep, timeout};
use steps::{
    kept, nothing_of_it_is_sent, reading, saved_over_a_synced_row, sent_as, started, sync, synced,
    told, waits_on,
};
use world::{World, row};

macro_rules! scenario {
    ($name:ident, $body:ident) => {
        #[test]
        fn $name() {
            block_on($body()).unwrap();
        }
    };
}

/// How long the server holds an answer, and when something happens meanwhile.
const HELD: u64 = 400;
const SOON: Duration = Duration::from_millis(100);

const FAILED: Result<(), SyncError> = Err(SyncError::Request(ErrorCode::ServerError));

// The end of a chapter.

/// A resend takes back no end another device reached, and this one takes it over.
async fn a_resend_keeps_the_end_of_the_server() {
    let (world, api, _reader) = reading().await;
    api.state().write(1, 9);
    api.state()
        .rewrite(1, |row| row.completion = Completion::Completed);
    drop(world.save(1, 7));
    synced(&world).await;
    let server = api.state().rows[&api::text_of(1)].clone();
    assert_eq!((server.page, server.completion), (7, Completion::Completed));
    assert_eq!(world.kept(1).unwrap().completion, Completion::Completed);
}

// What is the app's own save.

/// A move made after a delete this device had not heard of is removed, the lost answer of the
/// move before it or not: a deleted row is never the app's own save.
async fn an_own_save_does_not_undo_a_delete() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::LostAnswer);
    assert_eq!(sync(&world).await, FAILED);
    api.state().delete(1);
    drop(world.save(1, 6));
    synced(&world).await;
    synced(&world).await;
    assert!(world.kept(1).is_none());
    assert_eq!(api.page(1), None);
}

/// The opening of a chapter reached the server and its answer was lost: the move made after it
/// arrives.
async fn a_move_after_a_lost_opening_arrives() {
    let (world, api) = started().await;
    drop(world.save(1, 0));
    api.state().failures.push_back(Failure::LostAnswer);
    assert_eq!(sync(&world).await, FAILED);
    drop(world.save(1, 8));
    synced(&world).await;
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(8, 2), Some(8)));
}

/// The push of an opening never arrived, another device wrote the chapter as `other` makes it,
/// and this one reads on to page 8. What the server has in the end.
async fn after_a_failed_opening(other: fn(&mut Row)) -> (u64, Completion, u64) {
    let (world, api) = started().await;
    drop(world.save(1, 0));
    api.state().failures.push_back(Failure::Status(500));
    assert_eq!(sync(&world).await, FAILED);
    api.state().write(1, 0);
    api.state().rewrite(1, other);
    drop(world.save(1, 8));
    synced(&world).await;
    synced(&world).await;
    let row = api.state().rows[&api::text_of(1)].clone();
    (row.page, row.completion, row.total)
}

async fn another_page_or_end_is_never_the_apps_opening() {
    let further = after_a_failed_opening(|row| row.page = 5).await;
    assert_eq!(further, (5, Completion::Reading, 10));
    let finished = after_a_failed_opening(|row| row.completion = Completion::Completed).await;
    assert_eq!(finished, (0, Completion::Completed, 10));
    let longer = after_a_failed_opening(|row| row.total = 20).await;
    assert_eq!(longer, (0, Completion::Reading, 20));
}

/// What the note of an opening costs: a first page another device wrote by opening the chapter,
/// of the same total or none, is taken for ours, and no place is lost by it.
async fn anothers_opening_may_be_taken_for_ours() {
    let same = after_a_failed_opening(|_| {}).await;
    assert_eq!(same, (8, Completion::Reading, 10));
    let uncounted = after_a_failed_opening(|row| row.total = 0).await;
    assert_eq!(uncounted, (8, Completion::Reading, 10));
}

/// A move back to the first page is not an opening: its row has a stamp, and its push is matched
/// as any other, a finished row of the server included.
async fn a_first_page_with_a_base_is_matched_as_any_push() {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    drop(world.save(1, 0));
    api.state().failures.push_back(Failure::Status(500));
    assert_eq!(sync(&world).await, FAILED);
    api.state().write(1, 0);
    api.state()
        .rewrite(1, |row| row.completion = Completion::Completed);
    drop(world.save(1, 6));
    synced(&world).await;
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(6, 4), Some(6)));
}

/// A push of the end that did not arrive; another device is at the same page, not at the end.
async fn another_end_is_not_the_apps_own() {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    drop(world.save(1, 9));
    api.state().failures.push_back(Failure::Status(500));
    assert_eq!(sync(&world).await, FAILED);
    api.state().write(1, 9);
    synced(&world).await;
    assert_eq!(world.kept(1).unwrap().completion, Completion::Reading);
}

/// A push refused as invalid wrote nothing: the same page in a row of the server is another
/// device's.
async fn a_refused_row_is_not_taken_for_the_apps_own() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().refused.insert(api::text_of(1), "invalid");
    synced(&world).await;
    api.state().refused.clear();
    api.state().write(1, 4);
    drop(world.save(1, 2));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(4, 2), Some(4)));
}

/// A push that did not arrive; another device is at the same page of another number of pages.
async fn another_total_is_not_the_apps_own() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::Status(500));
    assert_eq!(sync(&world).await, FAILED);
    api.state().write(1, 4);
    api.state().rewrite(1, |row| row.total = 20);
    drop(world.save(1, 6));
    synced(&world).await;
    assert_eq!(kept(&world, 1), sent_as(4, 3));
}

/// The push reaches the server and the connection breaks before its answer.
#[derive(Debug)]
struct Broken(HttpSync);

async fn break_after(
    server: &HttpSync,
    scope: &Scope,
    pushed: (Option<&str>, &[ChapterProgress]),
) -> Result<PushAnswer, SyncError> {
    server.push(scope, pushed).await?;
    Err(SyncError::Request(ErrorCode::Transient))
}

impl SyncServer for Broken {
    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        self.0.pull(scope, since)
    }

    fn push<'call>(
        &'call self,
        scope: &'call Scope,
        pushed: (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer> {
        Box::pin(break_after(&self.0, scope, pushed))
    }

    fn mark_batch<'call>(
        &'call self,
        scope: &'call Scope,
        chapters: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer> {
        self.0.mark_batch(scope, chapters)
    }

    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        chapter: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        self.0.mark_one(scope, chapter)
    }
}

async fn a_push_of_a_broken_connection_is_remembered() {
    let (world, api) = saved_over_a_synced_row().await;
    let broken = Broken(world.sync.clone());
    let failed = world.progress.begin().sync(&broken).await;
    assert_eq!(failed, Err(SyncError::Request(ErrorCode::Transient)));
    drop(world.save(1, 6));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (waits_on(6, 2), Some(4)));
}

// When a chapter is known to be read from the server's position.

/// A run whose answer is held, and `then` while it is.
async fn meanwhile(world: &World, api: &Api, then: impl Future<Output = ()>) {
    api.state().delays.push_back(HELD);
    let later = async {
        sleep(SOON).await;
        then.await;
    };
    tokio::join!(synced(world), later);
}

/// A reader that saw the server's row only after the push went out did not read from it.
async fn known_is_what_it_was_when_the_rows_went_out() {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    let scope = world.progress.scope();
    let mut reader = world.progress.follow(&scope, &chapter(1));
    api.state().write(1, 9);
    drop(world.save(1, 4));
    let sees = async {
        world.progress.begin().pull(&world.sync).await.unwrap();
        told(&mut reader, 9).await;
        reader.seen();
    };
    meanwhile(&world, &api, sees).await;
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(9, 2), Some(9)));
}

/// A reader that left while its push was out is read by nobody.
async fn a_reader_that_left_is_not_resent_for() {
    let (world, api, reader) = reading().await;
    api.state().write(1, 9);
    drop(world.save(1, 4));
    meanwhile(&world, &api, async { drop(reader) }).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(9, 2), Some(9)));
}

/// An answer says nothing to a reader that opened after its request went out.
async fn a_chapter_opened_during_a_request_is_not_answered_by_it() {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    let opened: Mutex<Option<Opening>> = Mutex::new(None);
    let opens = async {
        let scope = world.progress.scope();
        *opened.lock().unwrap() = Some(world.progress.follow(&scope, &chapter(1)));
    };
    meanwhile(&world, &api, opens).await;
    api.state().write(1, 9);
    drop(world.save(1, 4));
    synced(&world).await;
    assert_eq!(api.page(1), Some(9));
}

/// A row that waited and was not answered says nothing of the server's position.
async fn a_refused_row_does_not_make_the_chapter_known() {
    let (world, api) = saved_over_a_synced_row().await;
    synced(&world).await;
    let scope = world.progress.scope();
    let _reader = world.progress.follow(&scope, &chapter(1));
    api.state().refused.insert(api::text_of(1), "invalid");
    drop(world.save(1, 5));
    synced(&world).await;
    api.state().refused.clear();
    api.state().write(1, 9);
    drop(world.save(1, 6));
    synced(&world).await;
    assert_eq!(api.page(1), Some(9));
}

// What holds a chapter back, and who is told.

/// Given page 9, with page 8 stored since.
async fn told_once_and_not_seen() -> (World, Api, Opening) {
    let (world, api, mut reader) = reading().await;
    api.state().write(1, 9);
    synced(&world).await;
    told(&mut reader, 9).await;
    api.state().write(1, 8);
    synced(&world).await;
    (world, api, reader)
}

/// The move made while there was more to see is said once all of it is seen, and once only.
fn said_once(reader: &mut Opening) {
    assert_eq!((reader.seen(), reader.seen()), (Held::Move, Held::Nothing));
}

/// Seeing releases what was given, not what came since.
async fn seen_releases_only_what_was_given() {
    let (world, api, mut reader) = told_once_and_not_seen().await;
    assert_eq!(reader.seen(), Held::Nothing);
    drop(world.save(1, 5));
    nothing_of_it_is_sent(&world, &api).await;
    told(&mut reader, 8).await;
    said_once(&mut reader);
    the_held_move_was_not_kept(&world, &api).await;
}

/// The move made while the reader had something to see is not there; the next one is sent.
async fn the_held_move_was_not_kept(world: &World, api: &Api) {
    synced(world).await;
    assert_eq!(api.page(1), Some(8));
    drop(world.save(1, 6));
    synced(world).await;
    assert_eq!(api.page(1), Some(6));
}

/// The newest of the positions that came before the reader looked.
async fn the_newest_position_is_given() {
    let (world, api, mut reader) = reading().await;
    api.state().write(1, 9);
    synced(&world).await;
    api.state().write(1, 8);
    synced(&world).await;
    told(&mut reader, 8).await;
    let quiet = timeout(Duration::from_millis(50), reader.news()).await;
    assert!(quiet.is_err());
}

/// One answer with two rows of a chapter tells the newer.
async fn the_newer_of_two_rows_of_an_answer_is_told() {
    let world = World::start().await;
    let scope = world.progress.scope();
    let mut reader = world.progress.follow(&scope, &chapter(1));
    let rows = [row(1, (5, 10), 1), row(1, (8, 10), 2)];
    world.pulled(&rows, Some(2)).await;
    told(&mut reader, 8).await;
}

async fn news_of_another_total_alone() {
    let (world, api, mut reader) = reading().await;
    api.state().write(1, 3);
    api.state().rewrite(1, |row| row.total = 20);
    synced(&world).await;
    let news = timeout(Duration::from_secs(1), reader.news()).await;
    let expected = Elsewhere::Row {
        page: 3,
        total_pages: Some(20),
        completion: Completion::Reading,
    };
    assert_eq!(news.ok().flatten(), Some(expected));
}

/// A reader of a session that ended holds nothing of the next one back.
async fn a_reader_of_an_older_session_holds_nothing() {
    let (world, api, mut reader) = reading().await;
    api.state().write(1, 9);
    synced(&world).await;
    told(&mut reader, 9).await;
    world.sign_out();
    world.sign_in(ADA);
    drop(world.save(1, 5));
    synced(&world).await;
    assert_eq!(api.page(1), Some(5));
}

/// A reader of one user is told nothing of the run of another.
async fn a_reader_is_told_nothing_of_another_user() {
    let (world, api, mut reader) = reading().await;
    world.switch_to_bob();
    api.state().write(1, 9);
    synced(&world).await;
    let quiet = timeout(Duration::from_millis(50), reader.news()).await;
    assert!(quiet.is_err());
}

/// The refused row of one user is not the row of another, at the same revision of the same
/// chapter.
async fn a_refused_row_is_of_its_user() {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    api.state().refused.insert(api::text_of(1), "invalid");
    synced(&world).await;
    api.state().refused.clear();
    world.switch_to_bob();
    let scope = world.progress.scope();
    world.progress.save(&scope, &image((1, 10, 2))).unwrap();
    synced(&world).await;
    let bob = world.progress.unsynced_progress(&user(BOB)).unwrap();
    assert_eq!((bob, api.page(1)), (Vec::new(), Some(2)));
}

scenario!(resend_keeps_the_end, a_resend_keeps_the_end_of_the_server);
scenario!(delete_stands, an_own_save_does_not_undo_a_delete);
scenario!(lost_opening, a_move_after_a_lost_opening_arrives);
scenario!(
    another_is_not_ours,
    another_page_or_end_is_never_the_apps_opening
);
scenario!(another_opening, anothers_opening_may_be_taken_for_ours);
scenario!(
    first_page_with_base,
    a_first_page_with_a_base_is_matched_as_any_push
);
scenario!(own_end, another_end_is_not_the_apps_own);
scenario!(own_total, another_total_is_not_the_apps_own);
scenario!(own_refused, a_refused_row_is_not_taken_for_the_apps_own);
scenario!(
    broken_connection,
    a_push_of_a_broken_connection_is_remembered
);
scenario!(known_when_sent, known_is_what_it_was_when_the_rows_went_out);
scenario!(left_in_flight, a_reader_that_left_is_not_resent_for);
scenario!(
    opened_in_flight,
    a_chapter_opened_during_a_request_is_not_answered_by_it
);
scenario!(
    refused_not_answered,
    a_refused_row_does_not_make_the_chapter_known
);
scenario!(seen_only_given, seen_releases_only_what_was_given);
scenario!(newest_given, the_newest_position_is_given);
scenario!(
    newer_of_two_rows,
    the_newer_of_two_rows_of_an_answer_is_told
);
scenario!(total_alone, news_of_another_total_alone);
scenario!(older_session, a_reader_of_an_older_session_holds_nothing);
scenario!(other_user_quiet, a_reader_is_told_nothing_of_another_user);
scenario!(refused_by_user, a_refused_row_is_of_its_user);
