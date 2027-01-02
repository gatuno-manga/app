//! The read marks of a run (`SYNC-C8`, `READ-O7`, `READ-G6`).

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "common/api.rs"]
pub mod api;
#[path = "common/world.rs"]
pub mod world;

use std::time::Duration;

use api::{Api, Batch, Failure, Meanwhile, nothing, text_of};
use common::{ADA, chapter, chapter_ref, image, user};
use gatuno_core::{ChapterId, ErrorCode};
use gatuno_progress::{ChapterRef, SyncError, SyncState};
use gatuno_testkit::block_on;
use world::World;

const BATCH: &str = "/chapters/batch/read";

macro_rules! scenario {
    ($name:ident, $body:ident) => {
        #[test]
        fn $name() {
            block_on($body()).unwrap();
        }
    };
}

async fn started() -> (World, Api) {
    let world = World::start().await;
    let api = Api::on(&world.server).await;
    (world, api)
}

async fn sync(world: &World) -> Result<(), SyncError> {
    world.progress.begin().sync(&world.sync).await
}

fn mark(world: &World, number: u32) {
    let scope = world.progress.scope();
    let marked = world.progress.mark_read(&scope, &chapter_ref(1, number));
    marked.unwrap();
}

/// The state of the mark of a chapter, `None` for no mark.
fn state(world: &World, number: u32) -> Option<SyncState> {
    let found = world.progress.read_mark(&user(ADA), &chapter(number));
    found.unwrap().map(|mark| mark.sync)
}

/// How many requests of the marks were made since the last call.
fn asked(api: &Api) -> usize {
    let paths = api.paths();
    api.forget();
    paths
        .iter()
        .filter(|path| path.contains("/chapters/"))
        .count()
}

/// Runs once and says how many requests of marks it made.
async fn run(world: &World, api: &Api) -> usize {
    api.forget();
    sync(world).await.expect("sync");
    asked(api)
}

/// The requests of marks of each of `times` runs.
async fn runs(world: &World, api: &Api, times: usize) -> Vec<usize> {
    let mut made = Vec::new();
    for _ in 0..times {
        made.push(run(world, api).await);
    }
    made
}

async fn marks_go_100_at_a_time() {
    let (world, api) = started().await;
    let scope = world.progress.scope();
    for number in 0..201 {
        let text = format!("123e4567-e89b-12d3-a456-42661418{number:04}");
        let marked = ChapterRef {
            book: common::book(1),
            chapter: ChapterId::new(&text).unwrap(),
        };
        world.progress.mark_read(&scope, &marked).unwrap();
    }
    sync(&world).await.unwrap();
    let waiting = world.progress.unsynced_read_marks(&user(ADA)).unwrap();
    assert!(waiting.is_empty());
    let state = api.state();
    let batches = state.requests.iter().filter(|(path, _)| path == BATCH);
    let sizes: Vec<usize> = batches
        .map(|(_, body)| body.as_array().unwrap().len())
        .collect();
    assert_eq!((sizes, state.marked.len()), (vec![100, 100, 1], 201));
}

async fn a_mark_made_again_while_it_was_sent_still_waits() {
    let (world, api) = started().await;
    mark(&world, 1);
    let progress = world.progress.clone();
    // The first request is the pull; the second is the batch.
    api.state().during.push_back(Box::new(nothing));
    api.state().during.push_back(Box::new(move |_| {
        let scope = progress.scope();
        progress.mark_read(&scope, &chapter_ref(1, 1)).unwrap();
    }));
    sync(&world).await.unwrap();
    assert_eq!(state(&world, 1), Some(SyncState::Unsynced));
    assert_eq!(run(&world, &api).await, 1);
    assert_eq!(state(&world, 1), Some(SyncState::Synced));
}

async fn marks_wait_for_a_run_whose_rows_were_sent() {
    let (world, api) = started().await;
    mark(&world, 1);
    drop(world.save(2, 1));
    api.state().failures.push_back(Failure::Status(500));
    assert_eq!(
        sync(&world).await,
        Err(SyncError::Request(ErrorCode::ServerError))
    );
    assert_eq!(asked(&api), 0);
}

async fn a_code_that_says_never_drops_the_mark() {
    let (world, api) = started().await;
    let reasons = ["chapter_not_found", "chapter_forbidden", "invalid"];
    for (number, reason) in (1..).zip(reasons) {
        mark(&world, number);
        api.state()
            .mark_reasons
            .insert(text_of(number), Some(reason));
    }
    sync(&world).await.unwrap();
    assert_eq!([1, 2, 3].map(|each| state(&world, each)), [None; 3]);
}

/// Refused with `reason`: sent five times, then kept on the device and left alone until the
/// chapter is marked again.
async fn given_up_after_five(reason: Option<&'static str>) {
    let (world, api) = started().await;
    mark(&world, 1);
    api.state().mark_reasons.insert(text_of(1), reason);
    assert_eq!(runs(&world, &api, 6).await, [1, 1, 1, 1, 1, 0]);
    assert_eq!(state(&world, 1), Some(SyncState::Unsynced));
    mark(&world, 1);
    assert_eq!(runs(&world, &api, 2).await, [1, 1]);
}

async fn a_temporary_failure_is_given_up_after_five() {
    Box::pin(given_up_after_five(Some("temporary_failure"))).await;
    Box::pin(given_up_after_five(None)).await;
    Box::pin(given_up_after_five(Some("a_new_code"))).await;
}

/// Makes the request after the one that is on its way fail.
fn failing(failure: Failure) -> Meanwhile {
    Box::new(move |state| state.failures.push_back(failure))
}

/// A batch refused whole with `status` for six runs: what of it counted shows in whether the
/// mark is still sent.
async fn still_sent_after(failure: Failure) -> bool {
    let (world, api) = started().await;
    mark(&world, 1);
    for _ in 0..6 {
        // The pull of the run is answered, the batch is not.
        api.state().during.push_back(Box::new(nothing));
        api.state().during.push_back(failing(failure));
        let _ = sync(&world).await;
    }
    assert_eq!(state(&world, 1), Some(SyncState::Unsynced));
    api.state().during.clear();
    api.state().failures.clear();
    run(&world, &api).await == 1
}

async fn a_refused_batch_counts_against_each_mark() {
    for status in [400, 403, 422] {
        let failure = Failure::Status(status);
        assert!(!Box::pin(still_sent_after(failure)).await, "{status}");
    }
}

async fn a_failure_that_says_nothing_of_a_mark_counts_nothing() {
    // A wait longer than a request waits by itself fails it at once.
    let throttled = Failure::Throttled(60);
    let others = [408, 500, 503].map(Failure::Status);
    for failure in std::iter::once(throttled).chain(others) {
        assert!(Box::pin(still_sent_after(failure)).await, "{failure:?}");
    }
}

/// `READ-G6`: api up to v2.7.0 answers 404 to the batch. It costs no mark, and each goes alone.
async fn without_the_batch_route_each_mark_goes_alone() {
    let (world, api) = started().await;
    api.state().batch = Batch::Missing;
    mark(&world, 1);
    mark(&world, 2);
    assert_eq!(run(&world, &api).await, 3);
    assert_eq!(state(&world, 1), Some(SyncState::Synced));
    assert_eq!(state(&world, 2), Some(SyncState::Synced));
}

async fn a_chapter_the_single_route_does_not_find_counts_a_refusal() {
    let (world, api) = started().await;
    api.state().batch = Batch::Missing;
    api.state().mark_reasons.insert(text_of(1), None);
    mark(&world, 1);
    assert_eq!(runs(&world, &api, 6).await, [2, 2, 2, 2, 2, 0]);
    assert_eq!(state(&world, 1), Some(SyncState::Unsynced));
}

/// The limit of the server ends the run; what went through stays sent.
async fn a_limit_on_the_single_route_keeps_what_was_sent() {
    let (world, api) = started().await;
    api.state().batch = Batch::Missing;
    mark(&world, 1);
    mark(&world, 2);
    // Pull, batch, the first mark, then the second, refused for good with "too many requests".
    for _ in 0..3 {
        api.state().during.push_back(Box::new(nothing));
    }
    api.state().during.push_back(Box::new(|state| {
        state.failures.push_back(Failure::Throttled(60));
    }));
    let failed = sync(&world).await;
    assert_eq!(failed, Err(SyncError::Request(ErrorCode::TooManyRequests)));
    assert_eq!(state(&world, 1), Some(SyncState::Synced));
    assert_eq!(state(&world, 2), Some(SyncState::Unsynced));
}

async fn a_guests_mark_is_adopted_and_sent() {
    let (world, api) = started().await;
    world.as_guest(|progress, scope| {
        progress.mark_read(scope, &chapter_ref(1, 1)).unwrap();
        progress.save(scope, &image((1, 10, 2))).unwrap();
    });
    sync(&world).await.unwrap();
    assert!(api.state().marked.contains(&text_of(1)));
}

async fn a_change_of_user_during_a_batch_stores_nothing() {
    let (world, api) = started().await;
    mark(&world, 1);
    api.state().delays.extend([0, 300]);
    let leave = async {
        gatuno_testkit::time::sleep(Duration::from_millis(100)).await;
        world.switch_to_bob();
    };
    let (failed, ()) = tokio::join!(sync(&world), leave);
    assert!(failed.is_err());
    assert_eq!(state(&world, 1), Some(SyncState::Unsynced));
}

scenario!(all_the_marks_of_a_run_are_sent, marks_go_100_at_a_time);
scenario!(
    marked_again,
    a_mark_made_again_while_it_was_sent_still_waits
);
scenario!(after_the_rows, marks_wait_for_a_run_whose_rows_were_sent);
scenario!(dropped_by_code, a_code_that_says_never_drops_the_mark);
scenario!(fifth_refusal, a_temporary_failure_is_given_up_after_five);
scenario!(refused_batch, a_refused_batch_counts_against_each_mark);
scenario!(
    nothing_counted,
    a_failure_that_says_nothing_of_a_mark_counts_nothing
);
scenario!(no_batch_route, without_the_batch_route_each_mark_goes_alone);
scenario!(
    single_not_found,
    a_chapter_the_single_route_does_not_find_counts_a_refusal
);
scenario!(
    single_limit,
    a_limit_on_the_single_route_keeps_what_was_sent
);
scenario!(adopted_mark, a_guests_mark_is_adopted_and_sent);
scenario!(
    change_of_user,
    a_change_of_user_during_a_batch_stores_nothing
);
