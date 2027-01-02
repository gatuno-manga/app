//! The databases of builds that stored a page when a text or a document chapter was opened.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::Path;
use std::sync::Arc;

use common::{ADA, chapter, scope_at, user};
use gatuno_content::Content;
use gatuno_progress::adapters::{MIGRATIONS, NEXT_SEQUENCE};
use gatuno_progress::{
    Answered, ChapterProgress, Completion, HistoryQuery, HistoryStore, ProgressStore, Pull,
    PullAnswer, PulledRow, RowState, Scope, ScopeSource, Stamp, StoredProgress, SyncState, Zone,
};
use gatuno_store::rusqlite::Row;
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};

/// The set before #941: version 1 alone.
const BEFORE: &[Migration] = MIGRATIONS.split_at(1).0;

/// The set before #548: versions 1 and 2.
const BEFORE_PULL: &[Migration] = MIGRATIONS.split_at(2).0;

const CURSOR: &str = "2026-02-03T04:05:06.789Z";

const BOOK: &str = "123e4567-e89b-12d3-a456-426614174001";

#[derive(Debug)]
struct Fixed(Scope);

impl ScopeSource for Fixed {
    fn current(&self) -> Scope {
        self.0.clone()
    }
}

fn database(path: &Path, migrations: &'static [Migration]) -> Database {
    let set = MigrationSet::new("gatuno-progress", Tier::Domain, migrations);
    // What a run reads of the content crate is beside it, as on a device.
    Database::open(path, &[Content::set(), set]).unwrap()
}

/// An unsynced row of the old build.
fn insert(database: &Database, number: u32, (page, total, completion): (u32, Option<u32>, &str)) {
    let sql = "INSERT INTO progress_entries (user_key, chapter_id, book_id, page, total_pages, \
               completion, revision, sync_state, sequence) \
               VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, 'unsynced', ?7)";
    let key = chapter(number);
    let values = (ADA, key.as_str(), BOOK, page, total, completion, number);
    database.connection().execute(sql, values).unwrap();
}

/// The store of a device that had an old build: a text chapter, a document one and an image one.
fn upgraded(path: &Path) -> StoredProgress {
    {
        let old = database(path, BEFORE);
        insert(&old, 1, (0, None, "completed"));
        insert(&old, 2, (7, None, "reading"));
        insert(&old, 3, (4, Some(10), "reading"));
    }
    let scopes = Arc::new(Fixed(scope_at(0, &user(ADA))));
    StoredProgress::new(Arc::new(database(path, MIGRATIONS)), scopes)
}

fn row(store: &StoredProgress, number: u32) -> ChapterProgress {
    let kept = store.progress(&user(ADA), &chapter(number)).unwrap();
    kept.unwrap()
}

#[test]
fn a_page_that_says_nothing_is_kept_and_not_sent_and_an_image_page_still_is() {
    let directory = tempfile::tempdir().unwrap();
    let store = upgraded(directory.path());
    let text = row(&store, 1);
    assert_eq!(
        (text.sync, text.completion),
        (SyncState::Synced, Completion::Reading),
        "it was completed by opening it"
    );
    let waiting = store.unsynced_progress(&user(ADA)).unwrap();
    assert_eq!(waiting, [row(&store, 3)], "the image chapter alone is sent");
}

#[test]
fn a_real_page_of_such_a_chapter_is_sent_again() {
    let directory = tempfile::tempdir().unwrap();
    let store = upgraded(directory.path());
    let scope = scope_at(0, &user(ADA));
    store.save(&scope, &common::image((1, 20, 4))).unwrap();
    let waiting = store.unsynced_progress(&user(ADA)).unwrap();
    assert!(waiting.contains(&row(&store, 1)));
}

#[test]
fn a_row_the_server_has_stamped_is_left_alone() {
    let directory = tempfile::tempdir().unwrap();
    {
        let old = database(directory.path(), BEFORE);
        insert(&old, 1, (4, None, "completed"));
        let sql = "UPDATE progress_entries SET server_stamp = 'stamp'";
        old.connection().execute(sql, []).unwrap();
    }
    let scopes = Arc::new(Fixed(scope_at(0, &user(ADA))));
    let store = StoredProgress::new(Arc::new(database(directory.path(), MIGRATIONS)), scopes);
    let kept = row(&store, 1);
    assert_eq!(
        (kept.sync, kept.completion),
        (SyncState::Unsynced, Completion::Completed)
    );
}

/// The store of a device that had the build before: a synced row and one that waits.
fn upgraded_for_a_pull(path: &Path) -> StoredProgress {
    {
        let old = database(path, BEFORE_PULL);
        insert(&old, 1, (4, Some(10), "reading"));
        insert(&old, 2, (4, Some(10), "reading"));
        let sql = "UPDATE progress_entries SET sync_state = 'synced' WHERE sequence = 1";
        old.connection().execute(sql, []).unwrap();
    }
    let scopes = Arc::new(Fixed(scope_at(0, &user(ADA))));
    StoredProgress::new(Arc::new(database(path, MIGRATIONS)), scopes)
}

#[test]
fn a_store_of_the_version_before_takes_a_pull() {
    let directory = tempfile::tempdir().unwrap();
    let store = upgraded_for_a_pull(directory.path());
    let scope = scope_at(0, &user(ADA));
    assert_eq!(store.cursor(&user(ADA)).unwrap(), None);
    let pulled = |number: u32| PulledRow {
        book: row(&store, 1).book,
        chapter: chapter(number),
        page: 8,
        total_pages: Some(10),
        completion: Completion::Reading,
        state: RowState::Live,
        stamp: Stamp::parse(CURSOR).unwrap(),
    };
    let answer = PullAnswer {
        rows: vec![pulled(1), pulled(2)],
        cursor: Some(CURSOR.to_owned()),
    };
    store.store_answer(&scope, &first_pull(answer)).unwrap();
    // A synced row with no stamp is older than any row of the server; the unsynced one waits.
    assert_eq!((row(&store, 1).page, row(&store, 2).page), (8, 4));
    assert_eq!(store.cursor(&user(ADA)).unwrap().as_deref(), Some(CURSOR));
}

/// A first pull that brought `answer`, as the store takes it.
fn first_pull(answer: PullAnswer) -> Answered {
    Answered {
        pull: Pull {
            since: None,
            answer,
        },
        pushed: Vec::new(),
    }
}

/// The set before #132: versions 1 to 4.
const BEFORE_HISTORY: &[Migration] = MIGRATIONS.split_at(4).0;

#[test]
fn a_row_of_before_the_history_takes_the_time_of_its_stamp_and_one_with_none_is_left_out() {
    let directory = tempfile::tempdir().unwrap();
    {
        let old = database(directory.path(), BEFORE_HISTORY);
        insert(&old, 1, (4, Some(10), "reading"));
        insert(&old, 2, (4, Some(10), "reading"));
        let sql = "UPDATE progress_entries SET server_stamp = '2026-02-03T04:05:06.789Z' \
                   WHERE sequence = 1";
        old.connection().execute(sql, []).unwrap();
    }
    let scopes = Arc::new(Fixed(scope_at(0, &user(ADA))));
    let store = StoredProgress::new(Arc::new(database(directory.path(), MIGRATIONS)), scopes);
    let query = HistoryQuery {
        before: None,
        wanted: 10,
        zone: Zone::Offset { minutes: 0 },
    };
    let page = store.history(&user(ADA), query);
    let found: Vec<_> = page.unwrap().entries;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].row.chapter, chapter(1));
    assert_eq!(found[0].read_at_millis, 1_770_091_506_789);
}

/// How SQLite would run a statement over an upgraded store.
fn plan(path: &Path, sql: &str) -> String {
    drop(upgraded(path));
    let upgraded = database(path, MIGRATIONS);
    let explain = format!("EXPLAIN QUERY PLAN {sql}");
    let step = |row: &Row<'_>| row.get(3);
    let found = upgraded.connection().query_row(&explain, [], step);
    found.unwrap()
}

#[test]
fn the_place_of_a_stored_row_is_found_without_reading_every_row() {
    let directory = tempfile::tempdir().unwrap();
    let found = plan(directory.path(), NEXT_SEQUENCE);
    // A `SCAN` reads all of the rows for each one a pull stores.
    assert!(found.starts_with("SEARCH"), "{found}");
    assert!(found.contains("progress_entries_sequence"), "{found}");
}
