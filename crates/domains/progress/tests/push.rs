//! The push and its results (#487, `SYNC-C2`, `SYNC-C15`), over the real session and client with
//! a mock that follows the rules of the api.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "common/api.rs"]
pub mod api;
#[path = "common/world.rs"]
pub mod world;

use std::sync::Arc;
use std::time::Duration;

use api::{Api, Failure, nothing, stamp, text_of};
use common::{ADA, BOB, Spec, chapter, image, save, user};
use gatuno_content::ChapterKind;
use gatuno_core::ErrorCode;
use gatuno_progress::{
    Completion, Elsewhere, Opening, Progress, SyncError, SyncState, UserKey, WriteError,
};
use gatuno_testkit::block_on;
use gatuno_testkit::time::timeout;
use serde_json::{Value, json};
use world::World;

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

async fn synced(world: &World) {
    sync(world).await.expect("sync");
}

/// The page, whether it waits and the base of a row.
type Kept = (u32, SyncState, Option<String>);

/// What Ada keeps of a chapter.
fn kept(world: &World, number: u32) -> Kept {
    let row = world.kept(number).expect("a row");
    (row.page, row.sync, row.server_stamp)
}

fn sent_as(page: u32, second: u32) -> Kept {
    (page, SyncState::Synced, Some(stamp(second)))
}

fn waits_on(page: u32, second: u32) -> Kept {
    (page, SyncState::Unsynced, Some(stamp(second)))
}

/// `(pageIndex, baseUpdatedAt)` of every row of every push.
fn pushed(api: &Api) -> Vec<Vec<(u64, Value)>> {
    let of_row = |row: &Value| {
        (
            row["pageIndex"].as_u64().unwrap(),
            row["baseUpdatedAt"].clone(),
        )
    };
    let pushes = api.pushes();
    pushes
        .iter()
        .map(|rows| rows.iter().map(of_row).collect())
        .collect()
}

/// A save of Ada's made while the next request is on its way.
fn saves_during(world: &World, api: &Api, (number, page): (u32, u32)) {
    let progress = world.progress.clone();
    api.state().during.push_back(Box::new(move |_| {
        let scope = progress.scope();
        progress.save(&scope, &image((number, 10, page))).unwrap();
    }));
}

/// Chapter 1 synced at page 3 on both sides (write 1), then saved at page 4.
async fn saved_over_a_synced_row() -> (World, Api) {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    drop(world.save(1, 4));
    api.forget();
    (world, api)
}

// What is sent.

async fn a_row_goes_with_its_base_total_and_completed() {
    let (world, api) = saved_over_a_synced_row().await;
    save_with_no_total(&world);
    synced(&world).await;
    assert_rows_sent(&api.pushes().remove(0));
    assert_eq!(kept(&world, 1), sent_as(4, 2));
    assert_eq!(kept(&world, 2), sent_as(7, 3));
    // Nothing waits: the next run is one pull, with the cursor of the last answer.
    api.forget();
    synced(&world).await;
    assert_eq!(api.paths(), ["/sync"]);
    assert_eq!(api.state().requests[0].1, json!({"lastSyncAt": stamp(3)}));
}

/// Page 7 of chapter 2, of which the number of pages is not known.
fn save_with_no_total(world: &World) {
    let scope = world.progress.scope();
    let unknown = Spec {
        book: 1,
        chapter: 2,
        kind: ChapterKind::Image,
        total_pages: None,
        page: 7,
    };
    world.progress.save(&scope, &save(unknown)).unwrap();
}

fn assert_rows_sent(rows: &[Value]) {
    let book = common::book(1);
    assert_eq!(
        rows[0],
        json!({"chapterId": text_of(1), "bookId": book.as_str(), "pageIndex": 4,
               "totalPages": 10, "completed": false, "baseUpdatedAt": stamp(1)})
    );
    // No total and no base: neither field is sent.
    assert_eq!(
        rows[1],
        json!({"chapterId": text_of(2), "bookId": book.as_str(), "pageIndex": 7,
               "completed": false})
    );
}

// `accepted`.

async fn a_save_during_an_accepted_push_stays_unsynced_on_the_new_base() {
    let (world, api) = saved_over_a_synced_row().await;
    saves_during(&world, &api, (1, 5));
    synced(&world).await;
    assert_eq!(kept(&world, 1), waits_on(5, 2));
    synced(&world).await;
    assert_eq!(kept(&world, 1), sent_as(5, 3));
    assert_eq!(api.page(1), Some(5));
}

// The app's own save.

async fn a_push_whose_answer_was_lost_is_the_apps_own_save() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::LostAnswer);
    assert_eq!(
        sync(&world).await,
        Err(SyncError::Request(ErrorCode::ServerError))
    );
    assert_eq!(kept(&world, 1), waits_on(4, 1));
    synced(&world).await;
    assert_eq!(kept(&world, 1), sent_as(4, 2));
}

async fn a_save_after_a_lost_answer_is_not_lost() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::LostAnswer);
    sync(&world).await.unwrap_err();
    drop(world.save(1, 6));
    synced(&world).await;
    // The conflict had the row of the first push: only its base is taken.
    assert_eq!(kept(&world, 1), waits_on(6, 2));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(6, 3), Some(6)));
}

/// Applied and lost, then two runs that reach nothing new: the first push is still known.
async fn a_lost_answer_is_remembered_through_later_failures() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::LostAnswer);
    sync(&world).await.unwrap_err();
    drop(world.save(1, 6));
    api.state().failures.push_back(Failure::Status(500));
    sync(&world).await.unwrap_err();
    drop(world.save(1, 7));
    synced(&world).await;
    assert_eq!(kept(&world, 1), waits_on(7, 2));
}

/// A push the server refused whole was not written, so the same position in a row of the server
/// is another device's.
async fn a_push_the_server_refused_is_not_taken_for_the_apps() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::Status(400));
    assert_eq!(
        sync(&world).await,
        Err(SyncError::Request(ErrorCode::Validation))
    );
    api.state().write(1, 4);
    drop(world.save(1, 2));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(4, 2), Some(4)));
}

/// Once the server answered, what was sent is no longer looked for in its rows.
async fn an_answered_push_is_forgotten() {
    let (world, api) = saved_over_a_synced_row().await;
    synced(&world).await;
    api.state().write(1, 4);
    drop(world.save(1, 2));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(4, 3), Some(4)));
}

/// The same revision is sent again and refused, and only then saved over: the push that was lost stays known.
async fn a_refusal_forgets_only_what_its_request_noted() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::LostAnswer);
    sync(&world).await.unwrap_err();
    api.state().failures.push_back(Failure::Status(400));
    sync(&world).await.unwrap_err();
    drop(world.save(1, 6));
    synced(&world).await;
    assert_eq!(kept(&world, 1), waits_on(6, 2));
}

// Every other conflict.

async fn a_conflict_takes_the_row_of_the_server() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().write(1, 9);
    synced(&world).await;
    assert_eq!(kept(&world, 1), sent_as(9, 2));
    assert_eq!(api.page(1), Some(9));
    // It is not sent again.
    api.forget();
    synced(&world).await;
    assert_eq!(api.paths(), ["/sync"]);
}

async fn a_save_during_a_conflict_stays_on_its_old_base_and_then_gives_way() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().write(1, 9);
    saves_during(&world, &api, (1, 5));
    synced(&world).await;
    assert_eq!(kept(&world, 1), waits_on(5, 1));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(9, 2), Some(9)));
}

/// `SYNC-C15`: a chapter opened before the first pull never wins with its page 0, also when a
/// reader has it open, saw the server's row and saved again during the push.
async fn a_row_with_no_base_never_wins() {
    let (world, api, mut reader) = opened_before_the_first_pull().await;
    saves_during(&world, &api, (1, 3));
    synced(&world).await;
    assert_eq!(api.page(1), Some(40));
    let row = world.kept(1).unwrap();
    assert_eq!((row.page, row.server_stamp), (3, None));
    told(&mut reader, 40).await;
    reader.seen();
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(40, 1), Some(40)));
}

/// The server at page 40; this device opened the chapter at page 0 and never pulled.
async fn opened_before_the_first_pull() -> (World, Api, Opening) {
    let (world, api) = started().await;
    api.state().write(1, 40);
    drop(world.save(1, 0));
    let scope = world.progress.scope();
    let reader = world.progress.follow(&scope, &chapter(1));
    (world, api, reader)
}

/// The reader is told of page `page`.
async fn told(reader: &mut Opening, page: u32) {
    let expected = Elsewhere::Row {
        page,
        total_pages: Some(10),
        completion: Completion::Reading,
    };
    let news = timeout(Duration::from_secs(1), reader.news()).await;
    assert_eq!(news.ok().flatten(), Some(expected));
}

/// The case of the review of #1009: the reader is told of the server's row before the next move
/// is sent.
async fn a_reader_is_told_before_its_next_move_is_sent() {
    let (world, api, mut reader) = moved_before_it_was_told().await;
    nothing_of_it_is_sent(&world, &api).await;
    told(&mut reader, 40).await;
    // Told is not yet seen.
    nothing_of_it_is_sent(&world, &api).await;
    reader.seen();
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(3, 2), Some(3)));
}

/// A run stored the server's row, and the reader moved before it looked at what it was told.
async fn moved_before_it_was_told() -> (World, Api, Opening) {
    let (world, api, reader) = opened_before_the_first_pull().await;
    synced(&world).await;
    assert_eq!(api.page(1), Some(40));
    drop(world.save(1, 3));
    (world, api, reader)
}

/// A run that is a pull only.
async fn nothing_of_it_is_sent(world: &World, api: &Api) {
    api.forget();
    synced(world).await;
    assert_eq!(api.paths(), ["/sync"]);
}

/// A reader that was dropped holds nothing back.
async fn a_closed_chapter_is_sent() {
    let (world, api) = started().await;
    api.state().write(1, 40);
    let scope = world.progress.scope();
    drop(world.save(1, 0));
    let reader = world.progress.follow(&scope, &chapter(1));
    synced(&world).await;
    drop(world.save(1, 3));
    drop(reader);
    synced(&world).await;
    assert_eq!(api.page(1), Some(3));
}

// While reading.

/// Ada reads chapter 1 from the server's position: synced at page 3, the reader registered and a
/// run that answered for it.
async fn reading() -> (World, Api, Opening) {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    let scope = world.progress.scope();
    let opening = world.progress.follow(&scope, &chapter(1));
    synced(&world).await;
    api.forget();
    (world, api, opening)
}

async fn a_conflict_while_reading_is_sent_once_more() {
    let (world, api, _reader) = reading().await;
    api.state().write(1, 9);
    drop(world.save(1, 4));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(4, 3), Some(4)));
    assert_eq!(
        pushed(&api),
        [vec![(4, json!(stamp(1)))], vec![(4, json!(stamp(2)))]]
    );
}

async fn a_second_conflict_takes_the_row_of_the_server() {
    let (world, api, mut reader) = reading().await;
    api.state().write(1, 9);
    drop(world.save(1, 4));
    // The other device writes again before the row is sent once more.
    api.state().during.push_back(Box::new(nothing));
    api.state()
        .during
        .push_back(Box::new(|state| state.write(1, 8)));
    synced(&world).await;
    assert_eq!(api.pushes().len(), 2);
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(8, 3), Some(8)));
    assert!(matches!(
        reader.news().await,
        Some(Elsewhere::Row { page: 8, .. })
    ));
}

async fn a_conflict_before_the_server_answered_is_not_sent_again() {
    let (world, api) = started().await;
    drop(world.save(1, 3));
    synced(&world).await;
    let scope = world.progress.scope();
    let _reader = world.progress.follow(&scope, &chapter(1));
    api.state().write(1, 9);
    drop(world.save(1, 4));
    api.forget();
    synced(&world).await;
    assert_eq!((pushed(&api).len(), api.page(1)), (1, Some(9)));
    assert_eq!(kept(&world, 1), sent_as(9, 2));
}

/// A save of the reader that is accepted makes the opening known, with no run before it.
async fn an_accepted_save_makes_the_chapter_known() {
    let (world, api) = started().await;
    let scope = world.progress.scope();
    let _reader = world.progress.follow(&scope, &chapter(1));
    drop(world.save(1, 3));
    synced(&world).await;
    api.state().write(1, 9);
    drop(world.save(1, 4));
    synced(&world).await;
    assert_eq!(api.page(1), Some(4));
}

/// The reader learns of another device's page that a run pulls, and its next move waits for it.
async fn a_pulled_position_is_told_and_an_echo_is_not() {
    let (world, api, mut reader) = reading().await;
    own_save_is_not_told(&world, &mut reader).await;
    api.state().write(1, 9);
    synced(&world).await;
    told(&mut reader, 9).await;
    drop(world.save(1, 5));
    nothing_of_it_is_sent(&world, &api).await;
    reader.seen();
    synced(&world).await;
    assert_eq!(api.page(1), Some(5));
}

/// Its own save, pushed and then pulled back.
async fn own_save_is_not_told(world: &World, reader: &mut Opening) {
    drop(world.save(1, 4));
    synced(world).await;
    synced(world).await;
    let quiet = timeout(Duration::from_millis(50), reader.news()).await;
    assert!(quiet.is_err());
}

// Deleted rows.

async fn a_conflict_with_a_deleted_row_removes_the_local_one_and_keeps_its_base() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().delete(1);
    synced(&world).await;
    assert!(world.kept(1).is_none());
    // The next save of the chapter writes it again, on the stamp of the delete.
    drop(world.save(1, 0));
    assert_eq!(kept(&world, 1), waits_on(0, 2));
    synced(&world).await;
    assert_eq!(api.page(1), Some(0));
}

async fn a_conflict_with_a_deleted_row_while_reading_writes_it_again() {
    let (world, api, _reader) = reading().await;
    api.state().delete(1);
    drop(world.save(1, 4));
    synced(&world).await;
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(4, 3), Some(4)));
}

async fn a_deleted_row_of_the_apps_own_save_goes() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::LostAnswer);
    sync(&world).await.unwrap_err();
    api.state().delete(1);
    synced(&world).await;
    assert!(world.kept(1).is_none());
}

// Refused rows.

async fn a_chapter_the_server_does_not_have_is_dropped_with_its_base() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().missing.insert(text_of(1));
    api.state().rows.remove(&text_of(1));
    synced(&world).await;
    assert!(world.kept(1).is_none());
    assert_eq!(base_of_a_new_save(&world), None);
}

/// The base a new save of chapter 1 would have.
fn base_of_a_new_save(world: &World) -> Option<String> {
    let saved = world.save(1, 0);
    saved.server_stamp
}

async fn a_missing_chapter_saved_again_during_the_push_stays() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().missing.insert(text_of(1));
    saves_during(&world, &api, (1, 5));
    synced(&world).await;
    assert_eq!(kept(&world, 1), waits_on(5, 1));
}

async fn refused_with(reason: &'static str) {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().refused.insert(text_of(1), reason);
    synced(&world).await;
    assert_eq!(kept(&world, 1), waits_on(4, 1));
    // Not sent again until it is saved again.
    nothing_of_it_is_sent(&world, &api).await;
    drop(world.save(1, 5));
    api.forget();
    synced(&world).await;
    assert_eq!(api.pushes().len(), 1);
    sent_by_a_new_process(&world, &api).await;
}

async fn sent_by_a_new_process(world: &World, api: &Api) {
    let session = Arc::clone(&world.session);
    let again = Progress::build(Arc::clone(&world.database), session);
    api.forget();
    again.begin().sync(&world.sync).await.unwrap();
    assert_eq!(api.pushes().len(), 1);
}

async fn an_invalid_row_is_kept_and_waits_for_a_save() {
    refused_with("invalid").await;
}

async fn a_reason_this_build_does_not_know_keeps_the_row() {
    refused_with("a_new_reason").await;
}

// Failures of the whole request, and answers that cannot be taken.

async fn a_failed_request(status: u16, code: ErrorCode) {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::Status(status));
    assert_eq!(sync(&world).await, Err(SyncError::Request(code)));
    assert_eq!(kept(&world, 1), waits_on(4, 1));
}

async fn a_request_that_fails_drops_nothing() {
    Box::pin(a_failed_request(400, ErrorCode::Validation)).await;
    Box::pin(a_failed_request(500, ErrorCode::ServerError)).await;
    Box::pin(a_failed_request(403, ErrorCode::NoAccess)).await;
}

/// `spoil` makes the answer to a push of two rows one that cannot be taken: nothing of it is
/// stored, the good result and the cursor included.
async fn cannot_take(spoil: fn(&mut Value), expected: SyncError) {
    let (world, api) = saved_over_a_synced_row().await;
    drop(world.save(2, 1));
    api.state().write(3, 2);
    api.state().spoil = Some(spoil);
    assert_eq!(sync(&world).await, Err(expected));
    assert_nothing_stored(&world);
    api.forget();
    synced(&world).await;
    assert_eq!(api.state().requests[0].1["lastSyncAt"], json!(stamp(1)));
    // The server had applied it: both are taken as the app's own.
    assert_eq!(kept(&world, 1), sent_as(4, 3));
}

fn assert_nothing_stored(world: &World) {
    assert_eq!(kept(world, 1), waits_on(4, 1));
    assert_eq!(world.kept(2).unwrap().server_stamp, None);
    assert!(world.kept(3).is_none());
}

fn without_a_result(data: &mut Value) {
    data["results"].as_array_mut().unwrap().pop();
}

fn with_an_index_out_of_range(data: &mut Value) {
    data["results"][1]["index"] = json!(2);
}

fn with_an_index_twice(data: &mut Value) {
    let first = data["results"][0].clone();
    data["results"].as_array_mut().unwrap().push(first);
}

fn without_a_stamp(data: &mut Value) {
    data["results"][1]["progress"]["updatedAt"] = Value::Null;
}

fn without_the_row(data: &mut Value) {
    data["results"][1]
        .as_object_mut()
        .unwrap()
        .remove("progress");
}

fn of_another_chapter(data: &mut Value) {
    data["results"][1]["chapterId"] = data["results"][0]["chapterId"].clone();
}

fn with_an_unknown_status(data: &mut Value) {
    data["results"][1]["status"] = json!("maybe");
}

async fn an_answer_that_cannot_be_taken_stores_nothing() {
    Box::pin(cannot_take(without_a_result, SyncError::Incomplete)).await;
    Box::pin(cannot_take(
        with_an_index_out_of_range,
        SyncError::Incomplete,
    ))
    .await;
    Box::pin(cannot_take(with_an_index_twice, SyncError::Incomplete)).await;
    Box::pin(cannot_take(without_a_stamp, SyncError::NoStamp)).await;
    Box::pin(cannot_take(without_the_row, SyncError::Malformed)).await;
    Box::pin(cannot_take(of_another_chapter, SyncError::Malformed)).await;
    Box::pin(cannot_take(with_an_unknown_status, SyncError::Malformed)).await;
}

// Many rows, two runs, another user.

/// Saves a page of `count` chapters.
fn save_many(world: &World, count: u32) {
    let scope = world.progress.scope();
    for number in 0..count {
        let mut each = image((1, 10, 2));
        let text = format!("123e4567-e89b-12d3-a456-42661418{number:04}");
        each.target.chapter = gatuno_core::ChapterId::new(&text).unwrap();
        world.progress.save(&scope, &each).unwrap();
    }
}

async fn more_than_500_rows_take_two_requests() {
    let (world, api) = started().await;
    save_many(&world, 501);
    synced(&world).await;
    let sizes: Vec<usize> = api.pushes().iter().map(Vec::len).collect();
    assert_eq!(sizes, [500, 1]);
    // The second request is asked with the cursor of the first answer.
    assert_eq!(api.state().requests[1].1["lastSyncAt"], json!(stamp(500)));
    let waiting = world.progress.unsynced_progress(&user(ADA)).unwrap();
    assert!(waiting.is_empty());
}

/// The first push is throttled; a newer save and another run come while it waits. The old page
/// does not arrive after the new one.
async fn two_runs_send_the_saves_of_a_chapter_in_their_order() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().failures.push_back(Failure::Throttled(1));
    let second = async {
        gatuno_testkit::time::sleep(Duration::from_millis(200)).await;
        drop(world.save(1, 6));
        sync(&world).await
    };
    let (first, second) = tokio::join!(sync(&world), second);
    assert_eq!((first, second), (Ok(()), Ok(())));
    let pages: Vec<u64> = pushed(&api).iter().map(|rows| rows[0].0).collect();
    assert_eq!(pages, [4, 4, 6]);
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(6, 3), Some(6)));
}

async fn a_change_of_user_during_a_push_stores_nothing() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().delays.push_back(300);
    let leave = async {
        gatuno_testkit::time::sleep(Duration::from_millis(100)).await;
        world.switch_to_bob();
    };
    let (run, ()) = tokio::join!(sync(&world), leave);
    assert_eq!(run, Err(SyncError::Write(WriteError::Stale)));
    assert_eq!(kept(&world, 1), waits_on(4, 1));
    let bob: UserKey = user(BOB);
    assert!(
        world
            .progress
            .progress(&bob, &chapter(1))
            .unwrap()
            .is_none()
    );
    // Bob's run sends nothing of Ada's.
    api.forget();
    synced(&world).await;
    assert_eq!(api.paths(), ["/sync"]);
}

async fn a_cancel_during_a_push_stores_nothing_and_frees_the_turn() {
    let (world, api) = saved_over_a_synced_row().await;
    api.state().delays.push_back(2_000);
    let operation = world.progress.begin();
    let scope = operation.scope().clone();
    let cancel = async {
        gatuno_testkit::time::sleep(Duration::from_millis(100)).await;
        world.progress.cancel(&scope);
    };
    let (run, ()) = tokio::join!(operation.sync(&world.sync), cancel);
    assert_eq!(run, Err(SyncError::Write(WriteError::Cancelled)));
    assert_eq!(kept(&world, 1), waits_on(4, 1));
    synced(&world).await;
    assert_eq!(kept(&world, 1), sent_as(4, 2));
}

async fn a_guest_sends_nothing() {
    let (world, api) = started().await;
    world.sign_out();
    drop(world.save(1, 3));
    synced(&world).await;
    assert!(api.paths().is_empty());
}

// The guest's rows and the screens.

async fn adopted_rows_are_sent_in_the_same_run() {
    let (world, api) = started().await;
    world.as_guest(|progress, scope| {
        progress.save(scope, &image((1, 10, 7))).unwrap();
    });
    synced(&world).await;
    assert_eq!(api.paths(), ["/sync", "/users/me/reading-progress/sync"]);
    assert_eq!((kept(&world, 1), api.page(1)), (sent_as(7, 1), Some(7)));
}

async fn a_send_wakes_the_screens() {
    let (world, _api) = saved_over_a_synced_row().await;
    let mut changes = world.progress.changes();
    synced(&world).await;
    let woken = timeout(Duration::from_millis(50), changes.changed()).await;
    assert_eq!(woken.ok(), Some(Some(())));
}

scenario!(
    a_row_is_sent_whole,
    a_row_goes_with_its_base_total_and_completed
);
scenario!(
    accepted_with_a_save_meanwhile,
    a_save_during_an_accepted_push_stays_unsynced_on_the_new_base
);
scenario!(own_save, a_push_whose_answer_was_lost_is_the_apps_own_save);
scenario!(
    own_save_and_a_newer_one,
    a_save_after_a_lost_answer_is_not_lost
);
scenario!(
    own_save_remembered,
    a_lost_answer_is_remembered_through_later_failures
);
scenario!(
    refused_push_forgotten,
    a_push_the_server_refused_is_not_taken_for_the_apps
);
scenario!(answered_forgotten, an_answered_push_is_forgotten);
scenario!(only_noted, a_refusal_forgets_only_what_its_request_noted);
scenario!(conflict, a_conflict_takes_the_row_of_the_server);
scenario!(
    conflict_with_a_save_meanwhile,
    a_save_during_a_conflict_stays_on_its_old_base_and_then_gives_way
);
scenario!(no_base_never_wins, a_row_with_no_base_never_wins);
scenario!(
    told_before_the_next_move,
    a_reader_is_told_before_its_next_move_is_sent
);
scenario!(closed_chapter, a_closed_chapter_is_sent);
scenario!(known_opening, a_conflict_while_reading_is_sent_once_more);
scenario!(
    second_conflict,
    a_second_conflict_takes_the_row_of_the_server
);
scenario!(
    unknown_opening,
    a_conflict_before_the_server_answered_is_not_sent_again
);
scenario!(accepted_opening, an_accepted_save_makes_the_chapter_known);
scenario!(pulled_news, a_pulled_position_is_told_and_an_echo_is_not);
scenario!(
    deleted_row,
    a_conflict_with_a_deleted_row_removes_the_local_one_and_keeps_its_base
);
scenario!(
    deleted_row_while_reading,
    a_conflict_with_a_deleted_row_while_reading_writes_it_again
);
scenario!(deleted_own_save, a_deleted_row_of_the_apps_own_save_goes);
scenario!(
    not_found,
    a_chapter_the_server_does_not_have_is_dropped_with_its_base
);
scenario!(
    not_found_with_a_save_meanwhile,
    a_missing_chapter_saved_again_during_the_push_stays
);
scenario!(invalid, an_invalid_row_is_kept_and_waits_for_a_save);
scenario!(
    unknown_reason,
    a_reason_this_build_does_not_know_keeps_the_row
);
scenario!(failed_request, a_request_that_fails_drops_nothing);
scenario!(bad_answer, an_answer_that_cannot_be_taken_stores_nothing);
scenario!(chunks, more_than_500_rows_take_two_requests);
scenario!(
    two_runs,
    two_runs_send_the_saves_of_a_chapter_in_their_order
);
scenario!(
    change_of_user,
    a_change_of_user_during_a_push_stores_nothing
);
scenario!(
    cancel,
    a_cancel_during_a_push_stores_nothing_and_frees_the_turn
);
scenario!(guest, a_guest_sends_nothing);
scenario!(adoption, adopted_rows_are_sent_in_the_same_run);
scenario!(changes, a_send_wakes_the_screens);
