//! The guest's rows and read marks (`SYNC-C4`, `READ-C26`, `READ-G5`): read until the first
//! pull, adopted or dropped by it.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "common/world.rs"]
pub mod world;

use common::{ADA, BOB, Spec, book, chapter, chapter_ref, image, save, user};
use gatuno_content::ChapterKind;
use gatuno_progress::{Completion, Progress, Scope, SyncState, UserKey};
use gatuno_testkit::block_on;
use world::{World, gone, row, stamp_at};

/// Each test is a function of its own, run over the runtime of the testkit.
macro_rules! scenario {
    ($name:ident, $body:ident) => {
        #[test]
        fn $name() {
            block_on($body()).unwrap();
        }
    };
}

fn save_pages(progress: &Progress, scope: &Scope, read: &[(u32, u32)]) {
    for &(number, page) in read {
        progress.save(scope, &image((number, 10, page))).unwrap();
    }
}

fn mark(progress: &Progress, scope: &Scope, numbers: [u32; 2]) {
    for number in numbers {
        progress.mark_read(scope, &chapter_ref(1, number)).unwrap();
    }
}

/// The guest reads these chapters of ten pages, to these pages, in this order.
fn guest_reads(world: &World, read: &[(u32, u32)]) {
    world.as_guest(|progress, scope| save_pages(progress, scope, read));
}

/// A guest row as migration 2 left it: no total, no stamp and waiting for no push.
fn old_guest_row(world: &World, number: u32) {
    let sql = "INSERT INTO progress_entries (user_key, chapter_id, book_id, page, total_pages, \
               completion, revision, sync_state, sequence) \
               VALUES ('guest', ?1, ?2, 0, NULL, 'reading', 1, 'synced', 99)";
    let chapter = chapter(number).as_str().to_owned();
    let values = (chapter, book(1).as_str().to_owned());
    world.database.connection().execute(sql, values).unwrap();
}

/// The page and whether it waits, of what Ada keeps of a chapter.
fn kept(world: &World, number: u32) -> Option<(u32, SyncState)> {
    world.kept(number).map(|row| (row.page, row.sync))
}

/// A guest who read chapters 1 to 5, and Ada's first pull after it: 1 is nobody's; 2 is on the
/// server; 3 was saved here by Ada; 4 is deleted in this answer; 5 was deleted in an earlier one.
async fn adopted_over_every_case() -> World {
    let world = World::start().await;
    world.pulled(&[gone(5, 1)], Some(1)).await;
    drop(world.save(3, 2));
    guest_reads(&world, &[(1, 7), (2, 7), (3, 7), (4, 7), (5, 7)]);
    let rows = [row(2, (4, 10), 2), gone(4, 2)];
    world.pulled(&rows, Some(2)).await;
    world
}

scenario!(
    guest_rows_are_adopted_only_where_the_account_has_no_row,
    only_where_there_is_none
);
async fn only_where_there_is_none() {
    let world = adopted_over_every_case().await;
    assert!(world.stored("guest").is_empty());
    assert_eq!(kept(&world, 1), Some((7, SyncState::Unsynced)));
    assert_eq!(kept(&world, 2), Some((4, SyncState::Synced)));
    assert_eq!(kept(&world, 3), Some((2, SyncState::Unsynced)));
    assert_eq!((kept(&world, 4), kept(&world, 5)), (None, None));
}

scenario!(
    an_adopted_row_has_no_base_and_waits_to_be_sent,
    adopted_waits
);
async fn adopted_waits() {
    let world = adopted_over_every_case().await;
    let adopted = world.kept(1).unwrap();
    let held = (adopted.total_pages, adopted.server_stamp.clone());
    assert_eq!(held, (Some(10), None));
    let waiting = world.progress.unsynced_progress(&user(ADA)).unwrap();
    assert!(waiting.contains(&adopted), "the next push sends it");
}

scenario!(
    a_pull_with_a_cursor_and_no_rows_adopts_what_was_read_since_the_sign_out,
    cursor_and_no_rows
);
async fn cursor_and_no_rows() {
    let world = World::start().await;
    world.pulled(&[row(1, (3, 10), 1)], Some(1)).await;
    guest_reads(&world, &[(1, 8), (2, 5)]);
    world.pulled(&[], Some(1)).await;
    let account = world.kept(1).unwrap();
    assert_eq!(account.page, 3, "never over the account's");
    assert_eq!(account.server_stamp, Some(stamp_at(1)));
    assert_eq!(kept(&world, 2), Some((5, SyncState::Unsynced)));
    assert!(world.stored("guest").is_empty());
}

scenario!(
    a_row_an_old_build_left_without_a_stamp_is_neither_read_nor_adopted,
    old_build
);
async fn old_build() {
    let world = World::start().await;
    old_guest_row(&world, 1);
    assert_eq!(world.kept(1), None);
    world.pulled(&[], None).await;
    assert!(world.stored("guest").is_empty());
    assert!(world.stored(ADA).is_empty());
}

/// Ada has a sent mark of chapter 2; a guest then marks 1 and 2.
fn marked_by_both(world: &World) {
    let scope = world.progress.scope();
    let own = chapter_ref(1, 2);
    world.progress.mark_read(&scope, &own).unwrap();
    let sql = "UPDATE progress_read_marks SET sync_state = 'synced'";
    world.database.connection().execute(sql, []).unwrap();
    world.as_guest(|progress, scope| mark(progress, scope, [1, 2]));
}

scenario!(every_guest_mark_is_adopted_and_waits_to_be_sent, marks);
async fn marks() {
    let world = World::start().await;
    marked_by_both(&world);
    // No mark falls through: only a position does.
    let before = world.progress.read_mark(&user(ADA), &chapter(1));
    assert_eq!(before.unwrap(), None);
    world.pulled(&[], None).await;
    let waiting = world.progress.unsynced_read_marks(&user(ADA)).unwrap();
    let chapters: Vec<_> = waiting.iter().map(|each| each.chapter.clone()).collect();
    assert_eq!(chapters, [chapter(1), chapter(2)]);
    let guest = world.progress.read_marks(&UserKey::Guest, &book(1));
    assert!(guest.unwrap().is_empty());
}

scenario!(
    a_second_account_gets_nothing_the_first_adopted,
    second_account
);
async fn second_account() {
    let world = World::start().await;
    guest_reads(&world, &[(1, 7)]);
    world.pulled(&[], None).await;
    world.switch_to_bob();
    world.pulled(&[], None).await;
    assert!(world.stored(BOB).is_empty());
    assert_eq!(world.stored(ADA).len(), 1);
}

/// A guest read chapters 1 and 2, then Ada saved 2, with no pull since.
async fn before_the_first_pull() -> World {
    let world = World::start().await;
    guest_reads(&world, &[(1, 7), (2, 3)]);
    drop(world.save(2, 5));
    world
}

scenario!(
    until_the_first_pull_the_account_reads_the_guest_row_where_it_has_none,
    falls_through
);
async fn falls_through() {
    let world = before_the_first_pull().await;
    assert_eq!(kept(&world, 1), Some((7, SyncState::Unsynced)));
    assert_eq!(kept(&world, 2), Some((5, SyncState::Unsynced)));
    let waiting = world.progress.unsynced_progress(&user(ADA)).unwrap();
    assert_eq!(waiting.len(), 1, "the guest's is not sent before adoption");
}

scenario!(the_queries_of_a_book_fall_through_too, queries_fall_through);
async fn queries_fall_through() {
    let world = before_the_first_pull().await;
    let ada = user(ADA);
    let listed = world.progress.book_progress(&ada, &book(1)).unwrap();
    let pages: Vec<_> = listed.iter().map(|each| each.page).collect();
    assert_eq!(
        pages,
        [5, 7],
        "the guest row of 2 is hidden by the account's"
    );
    assert_eq!(world.progress.recent_books(&ada).unwrap(), [book(1)]);
    let last = world.progress.last_read(&ada, &book(1)).unwrap();
    assert_eq!(last.unwrap().page, 5);
}

scenario!(
    a_chapter_the_account_deleted_does_not_show_the_guest_row,
    deleted_hides
);
async fn deleted_hides() {
    let world = World::start().await;
    world.pulled(&[gone(1, 1)], Some(1)).await;
    guest_reads(&world, &[(1, 7)]);
    assert_eq!(world.kept(1), None);
    assert!(world.progress.recent_books(&user(ADA)).unwrap().is_empty());
}

scenario!(
    opening_a_chapter_the_guest_read_stores_no_row_that_would_hide_the_servers,
    opening_stores_nothing
);
async fn opening_stores_nothing() {
    let world = World::start().await;
    guest_reads(&world, &[(1, 7)]);
    let scope = world.progress.scope();
    let opened = world.progress.open(&scope, &image((1, 10, 7))).unwrap();
    assert_eq!(opened, None);
    assert!(world.stored(ADA).is_empty());
    world.pulled(&[row(1, (2, 10), 1)], Some(1)).await;
    assert_eq!(kept(&world, 1), Some((2, SyncState::Synced)));
}

/// A save of page 2 of chapter 1 that says no total.
const UNKNOWN_TOTAL: Spec = Spec {
    book: 1,
    chapter: 1,
    kind: ChapterKind::Image,
    total_pages: None,
    page: 2,
};

scenario!(
    a_save_over_a_guest_row_keeps_its_completion_and_total,
    save_over_guest
);
async fn save_over_guest() {
    let world = World::start().await;
    guest_reads(&world, &[(1, 9)]);
    let scope = world.progress.scope();
    let saved = world.progress.save(&scope, &save(UNKNOWN_TOTAL)).unwrap();
    assert_eq!(saved.completion, Completion::Completed);
    assert_eq!((saved.total_pages, saved.server_stamp), (Some(10), None));
    world.pulled(&[], None).await;
    assert_eq!(kept(&world, 1), Some((2, SyncState::Unsynced)));
    assert!(world.stored("guest").is_empty());
}

scenario!(
    a_pull_that_only_adopts_wakes_those_who_show_progress,
    adoption_wakes
);
async fn adoption_wakes() {
    let world = World::start().await;
    guest_reads(&world, &[(1, 7)]);
    let mut changes = world.progress.changes();
    world.pulled(&[], None).await;
    let wait = std::time::Duration::from_millis(100);
    assert!(tokio::time::timeout(wait, changes.changed()).await.is_ok());
}

/// A guest read page 9 of ten, then Ada signed in while reading and moved to page 2.
async fn arrived_while_reading() -> World {
    let world = World::start().await;
    guest_reads(&world, &[(1, 9)]);
    let scope = world.progress.scope();
    let moved = world.progress.take_over(&scope, &save(UNKNOWN_TOTAL));
    assert!(moved.unwrap().is_some());
    world
}

scenario!(
    a_user_who_arrives_while_reading_goes_on_over_the_guest_row,
    takes_over
);
async fn takes_over() {
    let world = arrived_while_reading().await;
    let own = world.kept(1).unwrap();
    assert_eq!((own.page, own.completion), (2, Completion::Completed));
    assert_eq!(world.stored(ADA).len(), 1);
}

scenario!(
    a_user_who_arrives_keeps_a_row_of_their_own,
    takes_over_nothing
);
async fn takes_over_nothing() {
    let world = arrived_while_reading().await;
    let scope = world.progress.scope();
    let mut changes = world.progress.changes();
    let again = world.progress.take_over(&scope, &image((1, 10, 5)));
    assert_eq!(again.unwrap(), None);
    assert_eq!(kept(&world, 1), Some((2, SyncState::Unsynced)));
    let wait = std::time::Duration::from_millis(100);
    assert!(tokio::time::timeout(wait, changes.changed()).await.is_err());
}

scenario!(
    the_position_of_a_book_falls_through_too,
    position_falls_through
);
async fn position_falls_through() {
    let world = World::start().await;
    guest_reads(&world, &[(1, 7)]);
    assert_eq!(world.reached(), Some(chapter(1)));
    world.pulled(&[gone(1, 1)], Some(1)).await;
    assert_eq!(world.reached(), None);
}

scenario!(
    the_position_hides_a_guest_row_of_a_deleted_chapter,
    position_hides_deleted
);
async fn position_hides_deleted() {
    let world = World::start().await;
    world.pulled(&[gone(1, 1)], Some(1)).await;
    guest_reads(&world, &[(1, 7)]);
    assert_eq!(world.reached(), None);
}
