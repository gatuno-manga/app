//! The tables of the crate's own migration set. They live in the store directory, so a server
//! change removes them with no code here and a sign-out leaves them.

use gatuno_store::Migration;

/// The place of a row that is stored now in the recent order.
pub const NEXT_SEQUENCE: &str = "SELECT COALESCE(MAX(sequence), 0) + 1 FROM progress_entries";

/// The migrations of the crate's set.
///
/// `progress_entries` is keyed by (user, chapter): `user_key` is a user id or the guest's word.
/// `revision` rises on every local save; `sequence` orders rows by when they were last saved,
/// with no device clock; `server_stamp` is the slot for the stamp of the server. A read mark is
/// one row of `progress_read_marks` with the same keys and the same revision rule.
///
/// Version 2 (#941) is for the databases of builds that saved page 0 of a text chapter, and a
/// page of a document chapter, when it was opened. Those rows have no total, and their page says
/// nothing of where the reader was: sent, it would replace the position saved on the website.
/// They stay, as the last thing read, but wait for no push any more and are not completed: a
/// text chapter was when it was opened. The stamp stays empty, so any row of the server is newer. The next save makes such a row unsynced
/// again, with a real page.
///
/// Version 3 (#548) is what a pull keeps: the cursor of the server per user, and the stamp of a
/// chapter whose row was deleted on the server, the base of the next save of it. Read marks get
/// no order of their own (#717): each is sent on its own id and sending one twice is harmless.
/// The index on `sequence` is for [`NEXT_SEQUENCE`], which every stored row asks: without it a
/// first pull takes time in the square of its rows, with the store locked.
///
/// Version 4 (#487) is what a push keeps. `progress_sent` has the content of each push of a
/// chapter that got no answer, by the revision it had. `sent` of a row or a mark is the number
/// of the last list request of `content` when the server took it: until a later list arrives,
/// the device's value shows (#952). `refusals` counts the answers that refused a mark; a mark
/// made again starts at 0, its row being written anew.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: "CREATE TABLE progress_entries (\
          user_key TEXT NOT NULL, \
          chapter_id TEXT NOT NULL, \
          book_id TEXT NOT NULL, \
          page INTEGER NOT NULL CHECK (page >= 0), \
          total_pages INTEGER CHECK (total_pages IS NULL OR total_pages >= 0), \
          completion TEXT NOT NULL CHECK (completion IN ('reading', 'completed')), \
          revision INTEGER NOT NULL CHECK (revision >= 1), \
          sync_state TEXT NOT NULL CHECK (sync_state IN ('unsynced', 'synced')), \
          server_stamp TEXT, \
          sequence INTEGER NOT NULL, \
          PRIMARY KEY (user_key, chapter_id)); \
      CREATE INDEX progress_entries_book ON progress_entries (user_key, book_id, sequence); \
      CREATE INDEX progress_entries_sync ON progress_entries (user_key, sync_state); \
      CREATE TABLE progress_read_marks (\
          user_key TEXT NOT NULL, \
          chapter_id TEXT NOT NULL, \
          book_id TEXT NOT NULL, \
          revision INTEGER NOT NULL CHECK (revision >= 1), \
          sync_state TEXT NOT NULL CHECK (sync_state IN ('unsynced', 'synced')), \
          server_stamp TEXT, \
          PRIMARY KEY (user_key, chapter_id)); \
      CREATE INDEX progress_read_marks_book ON progress_read_marks (user_key, book_id); \
      CREATE INDEX progress_read_marks_sync ON progress_read_marks (user_key, sync_state);",
    },
    Migration {
        version: 2,
        sql: "UPDATE progress_entries SET sync_state = 'synced', completion = 'reading' \
              WHERE total_pages IS NULL AND server_stamp IS NULL;",
    },
    Migration {
        version: 3,
        sql: "CREATE TABLE progress_cursors (\
          user_key TEXT NOT NULL PRIMARY KEY, \
          cursor TEXT NOT NULL); \
      CREATE TABLE progress_deleted (\
          user_key TEXT NOT NULL, \
          chapter_id TEXT NOT NULL, \
          server_stamp TEXT NOT NULL, \
          PRIMARY KEY (user_key, chapter_id)); \
      CREATE INDEX progress_entries_sequence ON progress_entries (sequence);",
    },
    Migration {
        version: 4,
        sql: "ALTER TABLE progress_entries ADD COLUMN sent INTEGER; \
      ALTER TABLE progress_read_marks ADD COLUMN sent INTEGER; \
      ALTER TABLE progress_read_marks ADD COLUMN refusals INTEGER NOT NULL DEFAULT 0; \
      CREATE TABLE progress_sent (\
          user_key TEXT NOT NULL, \
          chapter_id TEXT NOT NULL, \
          revision INTEGER NOT NULL, \
          page INTEGER NOT NULL, \
          total_pages INTEGER, \
          completion TEXT NOT NULL, \
          PRIMARY KEY (user_key, chapter_id, revision));",
    },
];
