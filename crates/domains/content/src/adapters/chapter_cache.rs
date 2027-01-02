//! The cached chapters and manifests: the tables the crate's migration set adds for them, and
//! the reads and writes over them. Everything lives in the store, so a server change removes it
//! with no code here.

use std::collections::HashSet;
use std::sync::Arc;

use gatuno_core::{BookId, ChapterId, RequestScope};
use gatuno_session::Session;
use gatuno_store::rusqlite::{self, OptionalExtension};
use gatuno_store::{Database, Migration};

use super::chapter_rows::{self as rows, Listing, Persist, Several};
use super::owner::{OwnedRows, Shelf};
use crate::domain::{CacheError, Chapter, ChapterPage, ChapterQuery, Manifest, ServerRead};

/// The migration of the chapters. A chapter belongs to a cached book and goes with it
/// (`ON DELETE CASCADE`, as the eviction of #547 deletes only the book row), so a chapter of a
/// book that is not cached is not written. A chapter row comes from a list item or from the chapter
/// itself; `neighbours_known` is 0 until the second kind wrote it. `content_chapter_lists` says
/// which books had their list opened, which is what tells "nothing saved" from "no chapters".
pub(super) const MIGRATION: Migration = Migration {
    version: 2,
    sql: "CREATE TABLE content_chapters (\
              id TEXT PRIMARY KEY, \
              book_id TEXT NOT NULL REFERENCES content_books (id) ON DELETE CASCADE, \
              title TEXT, \
              chapter_index REAL NOT NULL, \
              language_code TEXT NOT NULL, \
              content_type TEXT NOT NULL, \
              scraping_status TEXT, \
              neighbours_known INTEGER NOT NULL DEFAULT 0, \
              previous_id TEXT, \
              next_id TEXT, \
              cached_at INTEGER NOT NULL, \
              last_accessed_at INTEGER NOT NULL); \
          CREATE INDEX content_chapters_book ON content_chapters (book_id, chapter_index); \
          CREATE TABLE content_chapter_lists (\
              book_id TEXT PRIMARY KEY REFERENCES content_books (id) ON DELETE CASCADE, \
              available_languages TEXT NOT NULL, \
              cached_at INTEGER NOT NULL); \
          CREATE TABLE content_manifests (\
              chapter_id TEXT PRIMARY KEY REFERENCES content_chapters (id) ON DELETE CASCADE, \
              kind TEXT NOT NULL, \
              unfinished TEXT, \
              text_format TEXT, \
              text_content TEXT, \
              document_format TEXT, \
              document_url TEXT, \
              document_size_bytes INTEGER, \
              cached_at INTEGER NOT NULL); \
          CREATE TABLE content_manifest_pages (\
              chapter_id TEXT NOT NULL REFERENCES content_chapters (id) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              page_index INTEGER NOT NULL, \
              url TEXT NOT NULL, \
              metadata TEXT, \
              PRIMARY KEY (chapter_id, position));",
};

/// Version 6 of the crate's set (#950): the read mark of the server, which the chapter list gives.
/// `NULL` is "not known": what the rows of before have until a list says it.
pub(super) const READ_MIGRATION: Migration = Migration {
    version: 6,
    sql: "ALTER TABLE content_chapters ADD COLUMN server_read INTEGER \
          CHECK (server_read IN (0, 1));",
};

/// Version 11 of the crate's set (#1044): the language each user chose to see of a book. No
/// foreign key, as the choice is the user's and outlives the cached row of the book.
pub(super) const LANGUAGE_MIGRATION: Migration = Migration {
    version: 11,
    sql: "CREATE TABLE content_book_languages (\
              owner TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              language_code TEXT NOT NULL, \
              PRIMARY KEY (owner, book_id));",
};

/// The cached chapters of the user of the session.
#[derive(Debug, Clone)]
pub(super) struct ChapterCache {
    rows: OwnedRows,
}

impl ChapterCache {
    pub(super) const fn new(database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            rows: OwnedRows::new(database, session),
        }
    }

    /// The scope of the session now, read when a request starts.
    pub(super) fn scope(&self) -> RequestScope {
        self.rows.scope()
    }

    pub(super) fn read_chapter(&self, chapter: &ChapterId) -> Result<Option<Chapter>, CacheError> {
        let found = self.rows.read(|shelf| rows::chapter(shelf, chapter));
        found.map_err(|cause| failed(&cause))
    }

    pub(super) fn read_book(&self, book: &BookId) -> Result<Vec<Chapter>, CacheError> {
        let found = self.rows.read(|shelf| rows::of_book(shelf, book));
        found.map_err(|cause| failed(&cause))
    }

    /// The cached manifest, for a call that asks the cache alone.
    pub(super) fn read_manifest(
        &self,
        chapter: &ChapterId,
    ) -> Result<Option<Manifest>, CacheError> {
        let found = self.rows.read(|shelf| rows::manifest(shelf, chapter));
        found.map_err(|cause| failed(&cause))
    }

    /// The cached manifest, for a request that started in `scope`.
    pub(super) fn manifest_for(
        &self,
        scope: &RequestScope,
        chapter: &ChapterId,
    ) -> Result<Option<Manifest>, CacheError> {
        let read = |shelf: Shelf<'_>| rows::manifest(shelf, chapter);
        let found = self.rows.read_for(scope, read);
        found.map_err(|cause| failed(&cause))
    }

    /// The cached answer to `query`, asked in `scope`; `None` when the list of the book was
    /// never cached.
    pub(super) fn page_for(
        &self,
        scope: &RequestScope,
        query: &ChapterQuery,
    ) -> Result<Option<ChapterPage>, CacheError> {
        let found = self.rows.read_for(scope, |shelf| rows::page(shelf, query));
        found.map_err(|cause| failed(&cause))
    }

    /// A fetched page of the list, asked for in `scope`, with the chapters this device has the
    /// content of kept ready: the list says `process` while the server scrapes one again.
    pub(super) fn keeping_open(&self, scope: &RequestScope, page: ChapterPage) -> ChapterPage {
        let keep = |chapter| keeping_row(self, scope, chapter);
        let chapters = page.chapters.into_iter().map(keep).collect();
        ChapterPage { chapters, ..page }
    }

    /// A page of the list of `book`, asked for in `scope`, where a chapter it says nothing of is
    /// read when the server last said so. A user gets such a page when the server answers it as a
    /// guest's. A stored "unread" is left out: it would pass for what this answer says.
    pub(super) fn keeping_read(
        &self,
        scope: &RequestScope,
        (book, page): (&BookId, ChapterPage),
    ) -> ChapterPage {
        let silent = scope.user_id().is_some() && page.chapters.iter().any(is_silent);
        let marked = silent.then(|| self.marked_read(scope, book));
        let marked = marked.unwrap_or_default();
        let keep = |chapter| keeping_mark(&marked, chapter);
        let chapters = page.chapters.into_iter().map(keep).collect();
        ChapterPage { chapters, ..page }
    }

    /// A cache that cannot be read counts as nothing stored.
    fn marked_read(&self, scope: &RequestScope, book: &BookId) -> HashSet<String> {
        let read = |shelf: Shelf<'_>| rows::marked_read(shelf, book).map(Some);
        let found = self.rows.read_for(scope, read);
        let marked = found.map_err(|cause| failed(&cause));
        marked.ok().flatten().unwrap_or_default()
    }

    /// A cache that cannot be read counts as nothing stored.
    fn holds_content(&self, scope: &RequestScope, chapter: &ChapterId) -> bool {
        let read = |shelf: Shelf<'_>| rows::holds_content(shelf, chapter).map(Some);
        let found = self.rows.read_for(scope, read);
        let held = found.map_err(|cause| failed(&cause));
        held.ok().flatten().unwrap_or(false)
    }

    /// The language the user of the session chose for `book`; none is every language.
    pub(super) fn language(&self, book: &BookId) -> Result<Option<String>, CacheError> {
        let found = self.rows.read(|shelf| chosen(shelf, book));
        found.map_err(|cause| failed(&cause))
    }

    /// Keeps the choice of a book's language, while `scope` is the session's; none forgets it.
    pub(super) fn keep_language(
        &self,
        scope: &RequestScope,
        choice: (&BookId, Option<&str>),
    ) -> Result<(), CacheError> {
        let written = self.rows.write(scope, |shelf| keep(shelf, choice));
        written.map_err(|cause| failed(&cause))
    }

    /// Writes a fetched page of the list of a book, while `scope` is the session's.
    pub(super) fn store_page(
        &self,
        scope: &RequestScope,
        listing: &Listing<'_>,
    ) -> Result<(), CacheError> {
        self.write(scope, listing)
    }

    /// Writes chapters asked for by their ids, while `scope` is the session's.
    pub(super) fn store_many(
        &self,
        scope: &RequestScope,
        chapters: &[Chapter],
    ) -> Result<(), CacheError> {
        self.write(scope, &Several(chapters))
    }

    /// Writes a fetched manifest with its chapter, while `scope` is the session's.
    pub(super) fn store_manifest(
        &self,
        scope: &RequestScope,
        manifest: &Manifest,
    ) -> Result<(), CacheError> {
        self.write(scope, manifest)
    }

    fn write(&self, scope: &RequestScope, value: &impl Persist) -> Result<(), CacheError> {
        let written = self.rows.write(scope, |shelf| value.persist(shelf));
        written.map_err(|cause| failed(&cause))
    }
}

fn chosen(shelf: Shelf<'_>, book: &BookId) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT language_code FROM content_book_languages \
               WHERE owner = ?1 AND book_id = ?2";
    let key = [shelf.owner, book.as_str()];
    let found = shelf.connection.query_row(sql, key, |row| row.get(0));
    found.optional()
}

fn keep(shelf: Shelf<'_>, (book, language): (&BookId, Option<&str>)) -> rusqlite::Result<()> {
    let forget = "DELETE FROM content_book_languages WHERE owner = ?1 AND book_id = ?2";
    shelf
        .connection
        .execute(forget, [shelf.owner, book.as_str()])?;
    let add = "INSERT INTO content_book_languages (owner, book_id, language_code) \
               VALUES (?1, ?2, ?3)";
    let chosen = language.map(|code| {
        shelf
            .connection
            .execute(add, [shelf.owner, book.as_str(), code])
    });
    chosen.transpose().map(drop)
}

fn keeping_row(cache: &ChapterCache, scope: &RequestScope, chapter: Chapter) -> Chapter {
    if chapter.is_unfinished() && cache.holds_content(scope, &chapter.chapter_id) {
        chapter.with_content()
    } else {
        chapter
    }
}

/// Whether the answer did not say if the chapter is read.
fn is_silent(chapter: &Chapter) -> bool {
    chapter.server_read == ServerRead::Unknown
}

fn keeping_mark(marked: &HashSet<String>, chapter: Chapter) -> Chapter {
    if is_silent(&chapter) && marked.contains(chapter.chapter_id.as_str()) {
        Chapter {
            server_read: ServerRead::Read,
            ..chapter
        }
    } else {
        chapter
    }
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the chapters cache failed");
    CacheError
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gatuno_core::{BookId, Generation, RequestScope};
    use gatuno_store::Database;

    use super::super::scope_fixture::parts;
    use super::{ChapterCache, Listing};
    use crate::domain::{ChapterPage, ChapterQuery};

    const BOOK: &str = "123e4567-e89b-12d3-a456-426614174001";

    fn cache() -> (ChapterCache, Arc<Database>) {
        let (database, session) = parts();
        (ChapterCache::new(Arc::clone(&database), session), database)
    }

    fn lists(database: &Database) -> i64 {
        let connection = database.connection();
        let sql = "SELECT COUNT(*) FROM content_chapter_lists";
        let found = connection.query_row(sql, [], |row| row.get(0));
        drop(connection);
        found.expect("count")
    }

    #[test]
    fn a_list_of_a_scope_that_moved_on_is_skipped_without_an_error() {
        let (cache, database) = cache();
        let query = ChapterQuery::new(BookId::new(BOOK).expect("id"));
        let page = ChapterPage {
            chapters: Vec::new(),
            next_cursor: None,
            available_languages: Vec::new(),
        };
        // The book is cached, so only the scope can be the reason for the skip.
        let seeded = database.connection().execute(
            "INSERT INTO content_books (owner, id, title, title_folded, cached_at, last_accessed_at) \
             VALUES ('guest', ?1, 'Akira', 'akira', 0, 0)",
            [BOOK],
        );
        seeded.expect("book");
        let stale = RequestScope::new(Generation::new(u64::MAX), None);
        assert!(!stale.is_current(&cache.scope()));
        assert_eq!(
            cache.store_page(&stale, &Listing::new(&query, &page)),
            Ok(())
        );
        assert_eq!(lists(&database), 0);
        let now = cache.scope();
        assert_eq!(cache.store_page(&now, &Listing::new(&query, &page)), Ok(()));
        assert_eq!(lists(&database), 1);
    }

    const CHOICE: Option<&str> = Some("en");

    fn signed_out_cache_with_a_choice() -> (ChapterCache, Arc<Database>, BookId) {
        let (cache, database) = cache();
        let book = BookId::new(BOOK).expect("id");
        let keep = |code| cache.keep_language(&cache.scope(), (&book, code));
        assert_eq!(keep(CHOICE), Ok(()));
        assert_eq!(keep(Some("pt-BR")), Ok(()));
        (cache, database, book)
    }

    #[test]
    fn the_choice_of_a_language_is_of_its_book_and_the_last_one_stands() {
        let (cache, _database, book) = signed_out_cache_with_a_choice();
        let other = BookId::new("123e4567-e89b-12d3-a456-426614174002").expect("id");
        assert_eq!(cache.language(&book), Ok(Some("pt-BR".to_owned())));
        assert_eq!(cache.language(&other), Ok(None));
        assert_eq!(cache.keep_language(&cache.scope(), (&book, None)), Ok(()));
        assert_eq!(cache.language(&book), Ok(None));
    }

    #[test]
    fn the_choice_of_another_user_is_not_seen() {
        let (cache, database, book) = signed_out_cache_with_a_choice();
        let sql = "UPDATE content_book_languages SET owner = 'someone'";
        database.connection().execute(sql, []).expect("moved");
        assert_eq!(cache.language(&book), Ok(None));
    }

    #[test]
    fn a_choice_of_a_scope_that_moved_on_is_not_kept() {
        let (cache, _database) = cache();
        let book = BookId::new(BOOK).expect("id");
        let stale = RequestScope::new(Generation::new(u64::MAX), None);
        assert_eq!(cache.keep_language(&stale, (&book, CHOICE)), Ok(()));
        assert_eq!(cache.language(&book), Ok(None));
    }
}
