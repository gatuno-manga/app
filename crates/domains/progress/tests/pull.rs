//! The pull and merge (#548), over the real session and client with answers in the shape of the
//! recorded one.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "common/world.rs"]
pub mod world;

use std::time::Duration;

use common::{ADA, book, chapter, chapter_ref, image, user};
use gatuno_content::ChapterKind;
use gatuno_core::ErrorCode;
use gatuno_progress::{
    Completion, PullAnswer, PulledRow, RowState, Stamp, SyncError, SyncState, UserKey, WriteError,
};
use gatuno_testkit::block_on;
use gatuno_testkit::wiremock::ResponseTemplate;
use serde_json::{Value, json};
use world::{Meanwhile, World, answer, gone, row, stamp_at, with};

/// A moment after the request went out, and how long the server holds its answer.
const SOON: Duration = Duration::from_millis(100);
const HELD: Duration = Duration::from_millis(500);

/// Each test is a function of its own, run over the runtime of the testkit.
macro_rules! scenario {
    ($name:ident, $body:ident) => {
        #[test]
        fn $name() {
            block_on($body()).unwrap();
        }
    };
}

/// A row as the port gives it.
fn pulled_row((number, page): (u32, u32), second: u32) -> PulledRow {
    PulledRow {
        book: book(1),
        chapter: chapter(number),
        page,
        total_pages: Some(10),
        completion: Completion::Reading,
        state: RowState::Live,
        stamp: Stamp::parse(&stamp_at(second)).unwrap(),
    }
}

fn given(rows: Vec<PulledRow>, cursor: u32) -> PullAnswer {
    PullAnswer {
        rows,
        cursor: Some(stamp_at(cursor)),
    }
}

/// The page and the base of what Ada keeps of a chapter.
fn place(world: &World, number: u32) -> Option<(u32, Option<String>)> {
    world
        .kept(number)
        .map(|kept| (kept.page, kept.server_stamp))
}

fn page_of(world: &World, number: u32) -> Option<u32> {
    world.kept(number).map(|kept| kept.page)
}

scenario!(
    a_pull_sends_the_cursor_of_the_user_and_not_synced_at,
    sends_the_cursor
);
async fn sends_the_cursor() {
    let world = World::start().await;
    world.pulled(&[], Some(9)).await;
    assert_eq!(world.sent().await, [json!({})]);
    // The cursor, not `syncedAt`, which the recorded answer has too.
    assert_eq!(world.cursor_sent().await, json!(stamp_at(9)));
}

scenario!(a_pulled_row_keeps_its_stamp_as_received, keeps_the_stamp);
async fn keeps_the_stamp() {
    let world = World::start().await;
    let stamp = "2026-02-03T04:05:07.5Z";
    let first = with(row(1, (3, 10), 7), "updatedAt", json!(stamp));
    world.pulled(&[first], Some(9)).await;
    assert_eq!(place(&world, 1), Some((3, Some(stamp.to_owned()))));
    let kept = world.kept(1).unwrap();
    assert_eq!((kept.sync, kept.total_pages), (SyncState::Synced, Some(10)));
    let waiting = world.progress.unsynced_progress(&user(ADA)).unwrap();
    assert!(waiting.is_empty());
}

scenario!(each_user_has_a_cursor_of_their_own, cursor_per_user);
async fn cursor_per_user() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 7)], Some(7)).await;
    world.switch_to_bob();
    assert_eq!(world.cursor_sent().await, Value::Null);
    world.sign_out();
    world.sign_in(ADA);
    assert_eq!(world.cursor_sent().await, json!(stamp_at(7)));
}

scenario!(a_guest_sends_nothing, guest_sends_nothing);
async fn guest_sends_nothing() {
    let world = World::start().await;
    world.sign_out();
    world.answers(&[row(1, (3, 10), 7)], Some(7)).await;
    world.pull().await.unwrap();
    assert!(world.sent().await.is_empty());
}

scenario!(an_older_or_equal_row_changes_nothing, older_changes_nothing);
async fn older_changes_nothing() {
    let world = World::start().await;
    world.pulled(&[row(1, (9, 10), 20)], Some(20)).await;
    let first = world.kept(1);
    world.pulled(&[row(1, (1, 10), 19)], None).await;
    assert_eq!(world.kept(1), first);
    world.pulled(&[row(1, (1, 10), 20)], None).await;
    assert_eq!(world.kept(1), first);
}

scenario!(a_newer_row_wins_as_a_whole, newer_wins);
async fn newer_wins() {
    let world = World::start().await;
    let done = with(row(1, (9, 10), 20), "completed", json!(true));
    world.pulled(&[done], Some(20)).await;
    let first = world.kept(1).unwrap();
    world.pulled(&[row(1, (2, 12), 21)], Some(21)).await;
    let kept = world.kept(1).unwrap();
    assert_eq!(place(&world, 1), Some((2, Some(stamp_at(21)))));
    let seen = (kept.total_pages, kept.completion);
    assert_eq!(seen, (Some(12), Completion::Reading));
    assert!(kept.revision > first.revision);
}

/// A row of chapter 1 stamped in `year`.
fn of_year(year: &str, page: u32, second: u32) -> Value {
    let stamp = stamp_at(second).replace("2026", year);
    with(row(1, (page, 10), second), "updatedAt", json!(stamp))
}

/// Stamps far from the clock of the machine, on either side of it.
async fn winner_in(year: &str) -> Option<u32> {
    let world = World::start().await;
    world.pulled(&[of_year(year, 5, 10)], None).await;
    world.pulled(&[of_year(year, 2, 11)], None).await;
    world.pulled(&[of_year(year, 8, 9)], None).await;
    page_of(&world, 1)
}

scenario!(
    the_server_stamp_alone_picks_the_winner_whatever_the_device_clock_says,
    skewed_clock
);
async fn skewed_clock() {
    assert_eq!(winner_in("1999").await, Some(2));
    assert_eq!(winner_in("2999").await, Some(2));
}

/// Whether the stamp of `one` is newer than the text `other`.
fn newer(one: &str, other: &str) -> bool {
    Stamp::parse(one).unwrap().is_newer_than(Some(other))
}

#[test]
fn stamps_are_ordered_as_times() {
    let later = "2026-02-03T04:05:06.5Z";
    let earlier = [
        "2026-02-03T04:05:06Z",
        "2026-02-03T04:05:06.499Z",
        "2026-02-03T04:05:05.900Z",
    ];
    assert!(earlier.iter().all(|older| newer(later, older)));
    assert!(!earlier.iter().any(|older| newer(older, later)));
    assert!(!newer(later, "2026-02-03T04:05:06.500Z"));
}

#[test]
fn equal_times_written_with_other_fractions_are_equal() {
    let pairs = [
        ("2026-02-03T04:05:06.5Z", "2026-02-03T04:05:06.500Z"),
        ("2026-02-03T04:05:06Z", "2026-02-03T04:05:06.000Z"),
    ];
    let later = |(one, other): &(&str, &str)| newer(one, other) || newer(other, one);
    assert!(!pairs.iter().any(later));
}

#[test]
fn a_row_with_no_stamp_is_older_than_any() {
    let stamp = Stamp::parse(&stamp_at(1)).unwrap();
    assert!(stamp.is_newer_than(None));
    assert!(stamp.is_newer_than(Some("stamp")));
}

#[test]
fn a_text_of_another_form_is_no_stamp() {
    let others = [
        "",
        "2026-02-03",
        "2026-02-03 04:05:06Z",
        "2026-02-03T04:05:06+01:00",
        "2026-02-03T04:05:06.Z",
        "2026-02-03T04:05:06.1aZ",
    ];
    assert!(others.iter().all(|other| Stamp::parse(other).is_none()));
}

scenario!(a_total_of_zero_is_stored_as_no_total, zero_total);
async fn zero_total() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 0), 1)], None).await;
    assert_eq!(world.kept(1).unwrap().total_pages, None);
}

scenario!(a_total_of_zero_keeps_the_one_of_the_row, zero_keeps_total);
async fn zero_keeps_total() {
    let world = World::start().await;
    world.pulled(&[row(2, (3, 10), 1)], None).await;
    world.pulled(&[row(2, (9, 0), 2)], None).await;
    let kept = world.kept(2).unwrap();
    assert_eq!((kept.page, kept.total_pages), (9, Some(10)));
    // The api completed nothing; the pages of the loaded chapter decide the reopening.
    assert_eq!(kept.completion, Completion::Reading);
    let image = |pages| kept.resume_page_in(ChapterKind::Image, pages);
    assert_eq!((image(10), image(12)), (0, 9));
}

scenario!(
    an_unsynced_row_is_not_replaced_and_keeps_the_stamp_it_was_read_on,
    unsynced_stays
);
async fn unsynced_stays() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    let saved = world.save(1, 4);
    let never_sent = world.save(2, 6);
    let theirs = [row(1, (8, 10), 30), row(2, (8, 10), 30)];
    world.pulled(&theirs, Some(30)).await;
    assert_eq!(world.kept(1), Some(saved));
    assert_eq!(world.kept(2), Some(never_sent));
    assert_eq!(place(&world, 1), Some((4, Some(stamp_at(1)))));
    assert_eq!(place(&world, 2), Some((6, None)));
}

scenario!(a_delete_leaves_an_unsynced_row, delete_leaves_unsynced);
async fn delete_leaves_unsynced() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    let saved = world.save(1, 4);
    world.pulled(&[gone(1, 40)], Some(40)).await;
    assert_eq!(world.kept(1), Some(saved));
}

scenario!(
    a_save_made_while_the_answer_is_held_is_not_replaced,
    save_while_held
);
async fn save_while_held() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    world.held((&[row(1, (8, 10), 30)], 30), HELD).await;
    let save = async {
        tokio::time::sleep(SOON).await;
        world.save(1, 4)
    };
    let (pulled, saved) = tokio::join!(world.pull(), save);
    pulled.unwrap();
    assert_eq!(world.kept(1), Some(saved));
    assert_eq!(place(&world, 1), Some((4, Some(stamp_at(1)))));
}

/// Two synced rows, of which the first is then deleted on the server.
async fn first_deleted() -> World {
    let world = World::start().await;
    let rows = [row(1, (3, 10), 1), row(2, (3, 10), 1)];
    world.pulled(&rows, Some(1)).await;
    world.pulled(&[gone(1, 5)], Some(5)).await;
    world
}

scenario!(a_deleted_row_removes_a_synced_one, delete_removes);
async fn delete_removes() {
    let world = first_deleted().await;
    assert_eq!(world.kept(1), None);
    assert!(world.kept(2).is_some());
    // An answer older than the delete, which came late, does not bring the row back.
    world.pulled(&[row(1, (3, 10), 4)], None).await;
    assert_eq!(world.kept(1), None);
}

scenario!(
    the_stamp_of_a_delete_is_the_base_of_the_next_save,
    delete_is_the_base
);
async fn delete_is_the_base() {
    let world = first_deleted().await;
    let saved = world.save(1, 0);
    assert_eq!(saved.sync, SyncState::Unsynced);
    assert_eq!(saved.server_stamp, Some(stamp_at(5)));
    assert_eq!(world.save(1, 1).server_stamp, Some(stamp_at(5)));
}

scenario!(
    a_saved_row_takes_over_the_stamp_of_its_delete,
    save_takes_stamp
);
async fn save_takes_stamp() {
    let world = first_deleted().await;
    assert_eq!(delete_stamps(&world), 1);
    drop(world.save(1, 0));
    assert_eq!(delete_stamps(&world), 0);
}

scenario!(
    the_first_opening_of_a_deleted_chapter_is_based_on_the_delete,
    opening_is_based
);
async fn opening_is_based() {
    let world = World::start().await;
    // A first pull with no cursor answers the deleted rows too.
    world.pulled(&[gone(1, 5)], Some(5)).await;
    assert_eq!(world.kept(1), None);
    let scope = world.progress.scope();
    let opened = world.progress.open(&scope, &image((1, 10, 0))).unwrap();
    assert_eq!(opened.unwrap().server_stamp, Some(stamp_at(5)));
}

/// The chapters that still have the stamp of a delete.
fn delete_stamps(world: &World) -> u32 {
    let sql = "SELECT COUNT(*) FROM progress_deleted";
    let connection = world.database.connection();
    connection.query_row(sql, [], |found| found.get(0)).unwrap()
}

scenario!(a_row_written_again_after_its_delete_comes_back, comes_back);
async fn comes_back() {
    let world = World::start().await;
    world.pulled(&[gone(1, 5)], Some(5)).await;
    world.pulled(&[row(1, (2, 10), 6)], Some(6)).await;
    // A chapter has a row or the stamp of its delete, never both (#487 drops a row with its
    // base).
    assert_eq!((page_of(&world, 1), delete_stamps(&world)), (Some(2), 0));
    world.pulled(&[gone(1, 7)], Some(7)).await;
    assert_eq!(world.save(1, 1).server_stamp, Some(stamp_at(7)));
}

scenario!(pulled_rows_are_recent_in_the_order_of_the_server, recent);
async fn recent() {
    let world = World::start().await;
    // The api answers the newest first.
    let rows = [row(2, (1, 10), 9), row(3, (1, 10), 5), row(1, (1, 10), 1)];
    world.pulled(&rows, Some(9)).await;
    let listed = world.progress.book_progress(&user(ADA), &book(1)).unwrap();
    let order: Vec<_> = listed.iter().map(|each| each.chapter.clone()).collect();
    assert_eq!(order, [chapter(2), chapter(3), chapter(1)]);
}

scenario!(
    an_answer_with_no_cursor_is_merged_and_leaves_the_stored_one,
    no_cursor
);
async fn no_cursor() {
    let world = World::start().await;
    world.pulled(&[], Some(3)).await;
    world.pulled(&[row(1, (2, 10), 4)], None).await;
    assert_eq!(page_of(&world, 1), Some(2));
    assert_eq!(world.cursor_sent().await, json!(stamp_at(3)));
}

/// What is stored under Ada's key and the guest's.
fn everything(world: &World) -> [Vec<(String, u32, String)>; 2] {
    [world.stored(ADA), world.stored("guest")]
}

/// A position and a mark of a guest, on chapter 3.
fn guest_reads(world: &World) {
    world.as_guest(|progress, scope| {
        progress.save(scope, &image((3, 10, 7))).unwrap();
        progress.mark_read(scope, &chapter_ref(1, 3)).unwrap();
    });
}

/// Ada after a first pull, with a save that waits and a guest that read since.
async fn with_work_waiting() -> World {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    drop(world.save(2, 6));
    guest_reads(&world);
    world
}

fn marks_waiting(world: &World) -> usize {
    let marks = world.progress.unsynced_read_marks(&user(ADA));
    marks.unwrap().len()
}

/// `reply` fails the next pull: nothing of it is stored.
async fn fails(reply: ResponseTemplate, expected: SyncError) {
    let world = with_work_waiting().await;
    let before = everything(&world);
    world.replies(reply).await;
    assert_eq!(world.pull().await, Err(expected));
    assert_eq!((everything(&world), marks_waiting(&world)), (before, 0));
    assert_eq!(world.cursor_sent().await, json!(stamp_at(1)));
}

fn replied(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(201).set_body_json(body)
}

/// An answer with a row that could be taken before the one `bad`.
fn beside_a_good_one(bad: Value) -> ResponseTemplate {
    replied(answer(&[row(1, (9, 10), 9), bad], Some(50)))
}

fn stamped_with(stamp: Value) -> ResponseTemplate {
    beside_a_good_one(with(row(4, (1, 10), 9), "updatedAt", stamp))
}

scenario!(a_row_without_a_server_stamp_fails_the_whole_pull, no_stamp);
async fn no_stamp() {
    Box::pin(fails(stamped_with(Value::Null), SyncError::NoStamp)).await;
    let odd = stamped_with(json!("yesterday"));
    Box::pin(fails(odd, SyncError::NoStamp)).await;
}

scenario!(
    a_failed_request_keeps_the_cursor_and_the_guest_rows,
    failed_request
);
async fn failed_request() {
    let failed = SyncError::Request(ErrorCode::ServerError);
    Box::pin(fails(ResponseTemplate::new(500), failed)).await;
}

scenario!(an_answer_of_another_shape_is_not_taken, another_shape);
async fn another_shape() {
    let wrapped = json!({ "data": answer(&[row(1, (9, 10), 9)], Some(50)) });
    Box::pin(fails(replied(wrapped), SyncError::Malformed)).await;
    let unnamed = with(row(4, (1, 10), 9), "chapterId", json!("four"));
    Box::pin(fails(beside_a_good_one(unnamed), SyncError::Malformed)).await;
    let mut cursor = answer(&[], None);
    cursor["readingProgress"]["cursor"] = json!("later");
    Box::pin(fails(replied(cursor), SyncError::Malformed)).await;
}

fn execute(world: &World, sql: &str) {
    world.database.connection().execute(sql, []).unwrap();
}

/// A pull whose last write fails: the cursor is written after the rows and the adoption.
async fn fails_at_the_cursor(world: &World) -> Result<(), SyncError> {
    let trigger = "CREATE TRIGGER full BEFORE INSERT ON progress_cursors \
                   BEGIN SELECT RAISE(ABORT, 'full'); END";
    execute(world, trigger);
    let rows = [row(1, (9, 10), 9), row(2, (1, 10), 9)];
    world.answers(&rows, Some(9)).await;
    let failed = world.pull().await;
    execute(world, "DROP TRIGGER full");
    failed
}

scenario!(
    a_pull_that_fails_after_the_answer_arrived_stores_none_of_it,
    fails_when_stored
);
async fn fails_when_stored() {
    let world = with_work_waiting().await;
    let before = everything(&world);
    let failed = fails_at_the_cursor(&world).await;
    let store = matches!(failed, Err(SyncError::Write(WriteError::Store(_))));
    assert!(store, "{failed:?}");
    assert_eq!(everything(&world), before);
    assert_eq!(world.cursor_sent().await, json!(stamp_at(1)));
}

/// What interferes with a pull while its answer is on the way.
#[derive(Debug, Clone, Copy)]
enum Interference {
    SignOut,
    ChangeOfUser,
    Cancel,
}

/// Runs a held pull of one row and interferes with it.
async fn interfered(world: &World, how: Interference) -> Result<(), SyncError> {
    let operation = world.progress.begin();
    world.held((&[row(1, (9, 10), 9)], 9), HELD).await;
    let meanwhile = async {
        tokio::time::sleep(SOON).await;
        match how {
            Interference::SignOut => world.sign_out(),
            Interference::ChangeOfUser => world.switch_to_bob(),
            Interference::Cancel => world.progress.cancel(operation.scope()),
        }
    };
    tokio::join!(operation.pull(&world.sync), meanwhile).0
}

/// A guest read since Ada's first pull; the next pull is interfered with.
async fn interrupted(how: Interference, expected: WriteError) {
    let world = World::start().await;
    world.pulled(&[], Some(1)).await;
    guest_reads(&world);
    let before = everything(&world);
    let failed = interfered(&world, how).await;
    assert_eq!(failed, Err(SyncError::Write(expected)));
    assert_eq!((everything(&world), marks_waiting(&world)), (before, 0));
    assert_eq!(cursor_of_ada(&world).await, json!(stamp_at(1)));
}

/// The cursor Ada sends after she signed in again.
async fn cursor_of_ada(world: &World) -> Value {
    world.sign_out();
    world.sign_in(ADA);
    world.cursor_sent().await
}

scenario!(
    a_sign_out_in_the_middle_of_a_pull_stores_adopts_and_drops_nothing,
    signed_out_while_held
);
async fn signed_out_while_held() {
    Box::pin(interrupted(Interference::SignOut, WriteError::Stale)).await;
}

scenario!(
    a_change_of_user_in_the_middle_of_a_pull_stores_nothing,
    changed_user_while_held
);
async fn changed_user_while_held() {
    Box::pin(interrupted(Interference::ChangeOfUser, WriteError::Stale)).await;
}

scenario!(
    a_cancel_in_the_middle_of_a_pull_stores_nothing,
    cancelled_while_held
);
async fn cancelled_while_held() {
    Box::pin(interrupted(Interference::Cancel, WriteError::Cancelled)).await;
}

scenario!(
    a_sign_out_between_the_answer_and_the_store_writes_nothing,
    signed_out_before_the_store
);
async fn signed_out_before_the_store() {
    let world = World::start().await;
    guest_reads(&world);
    let before = everything(&world);
    let server = Meanwhile {
        answer: given(vec![pulled_row((1, 9), 9)], 9),
        then: Box::new(|| world.sign_out()),
    };
    let failed = world.progress.begin().pull(&server).await;
    assert_eq!(failed, Err(SyncError::Write(WriteError::Stale)));
    assert_eq!(everything(&world), before);
    world.sign_in(ADA);
    assert_eq!(world.cursor_sent().await, Value::Null);
}

scenario!(
    a_cancel_between_the_answer_and_the_store_writes_nothing,
    cancelled_before_the_store
);
async fn cancelled_before_the_store() {
    let world = World::start().await;
    guest_reads(&world);
    let before = everything(&world);
    let operation = world.progress.begin();
    let server = Meanwhile {
        answer: given(vec![pulled_row((1, 9), 9)], 9),
        then: Box::new(|| world.progress.cancel(operation.scope())),
    };
    let failed = operation.pull(&server).await;
    assert_eq!(failed, Err(SyncError::Write(WriteError::Cancelled)));
    assert_eq!(everything(&world), before);
    assert_eq!(world.cursor_sent().await, Value::Null);
}

scenario!(
    a_pull_of_an_operation_of_another_user_sends_nothing,
    other_users_operation
);
async fn other_users_operation() {
    let world = World::start().await;
    world.answers(&[row(1, (3, 10), 1)], Some(1)).await;
    let operation = world.progress.begin();
    world.switch_to_bob();
    let failed = operation.pull(&world.sync).await;
    assert_eq!(failed, Err(SyncError::Write(WriteError::Stale)));
    assert!(world.sent().await.is_empty());
}

/// A whole pull from inside the server of another one.
fn pull_now(world: &World) {
    let run = tokio::runtime::Handle::current();
    tokio::task::block_in_place(|| run.block_on(world.pull())).unwrap();
}

/// Two rows, then a pull that asked since 1 and whose answer is stored after that of a later
/// one.
async fn older_answer_stored_last() -> World {
    let world = World::start().await;
    let rows = [row(1, (3, 10), 1), row(2, (3, 10), 1)];
    world.pulled(&rows, Some(1)).await;
    let newer_rows = [row(1, (8, 10), 20), gone(2, 20)];
    world.answers(&newer_rows, Some(20)).await;
    let older = Meanwhile {
        answer: given(vec![pulled_row((1, 5), 10), pulled_row((2, 5), 10)], 10),
        then: Box::new(|| pull_now(&world)),
    };
    world.progress.begin().pull(&older).await.unwrap();
    drop(older);
    world
}

scenario!(
    a_pull_that_ends_after_a_later_one_takes_nothing_back,
    older_answer_last
);
async fn older_answer_last() {
    let world = older_answer_stored_last().await;
    assert_eq!((page_of(&world, 1), page_of(&world, 2)), (Some(8), None));
    assert_eq!(world.cursor_sent().await, json!(stamp_at(20)));
}

/// Whether the pull of `rows` wakes those who show progress.
async fn wakes(world: &World, rows: &[Value]) -> bool {
    let mut changes = world.progress.changes();
    world.pulled(rows, None).await;
    let woken = tokio::time::timeout(SOON, changes.changed()).await;
    woken.is_ok()
}

scenario!(
    a_pull_that_changed_a_row_wakes_those_who_show_progress,
    wakes_on_change
);
async fn wakes_on_change() {
    let world = World::start().await;
    let new = wakes(&world, &[row(1, (3, 10), 1)]).await;
    let again = wakes(&world, &[row(1, (3, 10), 1)]).await;
    let nothing = wakes(&world, &[]).await;
    let deleted = wakes(&world, &[gone(1, 2)]).await;
    let told = wakes(&world, &[gone(1, 2)]).await;
    let woken = [new, again, nothing, deleted, told];
    assert_eq!(woken, [true, false, false, true, false]);
}

/// Pulls one more row and says whether those who show progress were told.
async fn told_of(world: &World, pulled: Value) -> bool {
    let mut changes = world.progress.changes();
    world.pulled(&[pulled], Some(2)).await;
    let woken = tokio::time::timeout(SOON, changes.changed()).await;
    woken.is_ok()
}

scenario!(a_pull_that_stored_rows_moves_the_position, position_moves);
async fn position_moves() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    assert_eq!(world.reached(), Some(chapter(1)));
    assert!(told_of(&world, row(2, (3, 10), 2)).await);
    assert_eq!(world.reached(), Some(chapter(2)));
}

const fn spawnable(_: &impl Send) {}

scenario!(a_pull_can_be_spawned, can_be_spawned);
async fn can_be_spawned() {
    let world = World::start().await;
    let operation = world.progress.begin();
    spawnable(&operation.pull(&world.sync));
}

scenario!(a_guest_key_reads_no_row_of_an_account, guest_reads_none);
async fn guest_reads_none() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    let guest = world.progress.progress(&UserKey::Guest, &chapter(1));
    assert_eq!(guest.unwrap(), None);
}

scenario!(
    a_pulled_row_was_read_at_the_stamp_of_the_server,
    read_at_the_stamp
);
async fn read_at_the_stamp() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 7)], Some(7)).await;

    let utc = gatuno_progress::Zone::Offset { minutes: 0 };
    let query = gatuno_progress::HistoryQuery {
        before: None,
        wanted: 10,
        zone: utc,
    };
    let page = world.progress.history(&user(ADA), query).unwrap();
    let read: Vec<_> = page
        .entries
        .iter()
        .map(|each| each.read_at_millis)
        .collect();
    // 2026-02-03T04:05:07.000Z: the stamp of the server, not the time of the pull.
    assert_eq!(read, [1_770_091_507_000]);
}
