//! Version 5 of the crate's set: every cached row belongs to the user it was stored for (#804).

use gatuno_store::Migration;

/// The tables again, each with an `owner` in its key: the word `guest` or a user id. The same
/// book is one row for each user who saw it. The names of authors and tags stay shared, as they
/// are read only through the links of a book.
///
/// The rows of the versions before are dropped: they do not say whose they are, and the wipe of
/// a sign-out leaves some of an earlier user (the books a download pins, all of them when it
/// failed), so giving them to the user of the session could show them to the wrong one. No
/// release has these tables, and an online load fills them again.
pub(super) const MIGRATION: Migration = Migration {
    version: 5,
    sql: "DROP TABLE content_manifest_pages; \
          DROP TABLE content_manifests; \
          DROP TABLE content_chapter_lists; \
          DROP TABLE content_chapters; \
          DROP TABLE content_book_sensitive_content; \
          DROP TABLE content_book_tags; \
          DROP TABLE content_book_authors; \
          DROP TABLE content_books; \
          DROP TABLE content_tag_list; \
          DROP TABLE content_author_list; \
          DROP TABLE content_list_loads; \
          DELETE FROM content_tags; \
          DELETE FROM content_authors; \
          CREATE TABLE content_books (\
              owner TEXT NOT NULL, \
              id TEXT NOT NULL, \
              title TEXT NOT NULL, \
              title_folded TEXT NOT NULL, \
              description TEXT, \
              cover TEXT, \
              cover_metadata TEXT, \
              type TEXT, \
              publication INTEGER, \
              total_chapters INTEGER, \
              created_at TEXT, \
              updated_at TEXT, \
              relations_known INTEGER NOT NULL DEFAULT 0, \
              cached_at INTEGER NOT NULL, \
              last_accessed_at INTEGER NOT NULL, \
              PRIMARY KEY (owner, id)); \
          CREATE INDEX content_books_created_at ON content_books (owner, created_at); \
          CREATE INDEX content_books_id ON content_books (id); \
          CREATE TABLE content_book_authors (\
              owner TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              author_id TEXT NOT NULL REFERENCES content_authors (id) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              PRIMARY KEY (owner, book_id, author_id), \
              FOREIGN KEY (owner, book_id) REFERENCES content_books (owner, id) \
                  ON DELETE CASCADE); \
          CREATE INDEX content_book_authors_author ON content_book_authors (author_id); \
          CREATE TABLE content_book_tags (\
              owner TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              tag_id TEXT NOT NULL REFERENCES content_tags (id) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              PRIMARY KEY (owner, book_id, tag_id), \
              FOREIGN KEY (owner, book_id) REFERENCES content_books (owner, id) \
                  ON DELETE CASCADE); \
          CREATE INDEX content_book_tags_tag ON content_book_tags (tag_id); \
          CREATE TABLE content_book_sensitive_content (\
              owner TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              name TEXT NOT NULL, \
              PRIMARY KEY (owner, book_id, name), \
              FOREIGN KEY (owner, book_id) REFERENCES content_books (owner, id) \
                  ON DELETE CASCADE); \
          CREATE TABLE content_chapters (\
              owner TEXT NOT NULL, \
              id TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              title TEXT, \
              chapter_index REAL NOT NULL, \
              language_code TEXT NOT NULL, \
              content_type TEXT NOT NULL, \
              scraping_status TEXT, \
              neighbours_known INTEGER NOT NULL DEFAULT 0, \
              previous_id TEXT, \
              next_id TEXT, \
              cached_at INTEGER NOT NULL, \
              last_accessed_at INTEGER NOT NULL, \
              PRIMARY KEY (owner, id), \
              FOREIGN KEY (owner, book_id) REFERENCES content_books (owner, id) \
                  ON DELETE CASCADE); \
          CREATE INDEX content_chapters_book ON content_chapters (owner, book_id, chapter_index); \
          CREATE TABLE content_chapter_lists (\
              owner TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              available_languages TEXT NOT NULL, \
              cached_at INTEGER NOT NULL, \
              PRIMARY KEY (owner, book_id), \
              FOREIGN KEY (owner, book_id) REFERENCES content_books (owner, id) \
                  ON DELETE CASCADE); \
          CREATE TABLE content_manifests (\
              owner TEXT NOT NULL, \
              chapter_id TEXT NOT NULL, \
              kind TEXT NOT NULL, \
              unfinished TEXT, \
              text_format TEXT, \
              text_content TEXT, \
              document_format TEXT, \
              document_url TEXT, \
              document_size_bytes INTEGER, \
              cached_at INTEGER NOT NULL, \
              PRIMARY KEY (owner, chapter_id), \
              FOREIGN KEY (owner, chapter_id) REFERENCES content_chapters (owner, id) \
                  ON DELETE CASCADE); \
          CREATE TABLE content_manifest_pages (\
              owner TEXT NOT NULL, \
              chapter_id TEXT NOT NULL, \
              position INTEGER NOT NULL, \
              page_index INTEGER NOT NULL, \
              url TEXT NOT NULL, \
              metadata TEXT, \
              PRIMARY KEY (owner, chapter_id, position), \
              FOREIGN KEY (owner, chapter_id) REFERENCES content_chapters (owner, id) \
                  ON DELETE CASCADE); \
          CREATE TABLE content_tag_list (\
              owner TEXT NOT NULL, \
              id TEXT NOT NULL, \
              name TEXT NOT NULL, \
              position INTEGER NOT NULL, \
              PRIMARY KEY (owner, id)); \
          CREATE TABLE content_author_list (\
              owner TEXT NOT NULL, \
              id TEXT NOT NULL, \
              name TEXT NOT NULL, \
              position INTEGER NOT NULL, \
              PRIMARY KEY (owner, id)); \
          CREATE TABLE content_list_loads (\
              owner TEXT NOT NULL, \
              list TEXT NOT NULL, \
              cached_at INTEGER NOT NULL, \
              PRIMARY KEY (owner, list));",
};

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gatuno_store::{Database, MigrationSet, Tier};

    use super::super::cache::MIGRATIONS;

    fn open(root: &Path, migrations: &'static [gatuno_store::Migration]) -> Database {
        let set = MigrationSet::new("gatuno-content", Tier::Domain, migrations);
        Database::open(root, &[set]).expect("store")
    }

    fn rows_of(database: &Database, table: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        let connection = database.connection();
        let count = connection.query_row(&sql, [], |row| row.get(0));
        drop(connection);
        count.expect("count")
    }

    #[test]
    fn rows_that_do_not_say_whose_they_are_are_dropped() {
        let root = tempfile::tempdir().expect("dir");
        let before = open(root.path(), &MIGRATIONS[..4]);
        let seeded = before.connection().execute_batch(
            "INSERT INTO content_books (id, title, cached_at, last_accessed_at) \
                 VALUES ('b', 'Akira', 0, 0); \
             INSERT INTO content_chapters (id, book_id, chapter_index, language_code, \
                 content_type, cached_at, last_accessed_at) VALUES ('c', 'b', 1, 'en', 'text', 0, 0); \
             INSERT INTO content_manifests (chapter_id, kind, cached_at) VALUES ('c', 'text', 0); \
             INSERT INTO content_tag_list (id, name, position) VALUES ('t', 'Action', 0); \
             INSERT INTO content_list_loads (list, cached_at) VALUES ('tags', 0);",
        );
        seeded.expect("rows");
        drop(before);

        let after = open(root.path(), MIGRATIONS);
        let counts = [
            "content_books",
            "content_chapters",
            "content_manifests",
            "content_tag_list",
            "content_list_loads",
        ]
        .map(|table| rows_of(&after, table));
        assert_eq!(counts, [0; 5]);
    }
}
