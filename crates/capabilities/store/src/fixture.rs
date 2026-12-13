//! Fixture migration sets for tests of the store: two crates, two versions each.
//!
//! `store` owns no table, so its own tests, the upgrade test and the snapshot command run on
//! these. The "released" sets are the schema of the previous release; the "current" sets add
//! a version to each. The snapshot command writes from the released sets until the first real
//! set exists (the schema at the v1.0.0 tag).

use crate::{Migration, MigrationSet, Tier};

/// The name of the domain-tier fixture set.
pub const NOTES: &str = "fixture-notes";
/// The name of the feature-tier fixture set. It owns a table that holds a note id with no foreign key.
pub const MARKS: &str = "fixture-marks";

const NOTES_V1: Migration = Migration {
    version: 1,
    sql: "CREATE TABLE notes (id INTEGER PRIMARY KEY, body TEXT NOT NULL);",
};
const NOTES_V2: Migration = Migration {
    version: 2,
    sql: "ALTER TABLE notes ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;",
};
const MARKS_V1: Migration = Migration {
    version: 1,
    // `note_id` points at another set's row by id, with no foreign key.
    sql: "CREATE TABLE marks (id INTEGER PRIMARY KEY, note_id INTEGER NOT NULL);",
};
const MARKS_V2: Migration = Migration {
    version: 2,
    sql: "CREATE INDEX marks_by_note ON marks (note_id);",
};

const NOTES_RELEASED: &[Migration] = &[NOTES_V1];
const NOTES_CURRENT: &[Migration] = &[NOTES_V1, NOTES_V2];
const MARKS_RELEASED: &[Migration] = &[MARKS_V1];
const MARKS_CURRENT: &[Migration] = &[MARKS_V1, MARKS_V2];

/// The sets of the previous release.
#[must_use]
pub const fn released() -> [MigrationSet; 2] {
    [
        MigrationSet::new(NOTES, Tier::Domain, NOTES_RELEASED),
        MigrationSet::new(MARKS, Tier::Feature, MARKS_RELEASED),
    ]
}

/// The sets of the current build: one version past the release in each set.
#[must_use]
pub const fn current() -> [MigrationSet; 2] {
    [
        MigrationSet::new(NOTES, Tier::Domain, NOTES_CURRENT),
        MigrationSet::new(MARKS, Tier::Feature, MARKS_CURRENT),
    ]
}
