//! The cached books: the tables of the crate's own migration set, and the reads and writes
//! over them. Everything lives in the store, so a server change removes it with no code here.

use std::sync::Arc;

use gatuno_core::{BookId, RequestScope};
use gatuno_session::Session;
use gatuno_store::rusqlite::{self, Connection};
use gatuno_store::{Database, Migration};

use super::rows;
use crate::domain::{Book, BookPage, CacheError, ListQuery};

/// The migrations of the crate's set.
///
/// Version 3 is the tag list and the author list, each a
/// whole answer replaced as one, with `content_list_loads` saying which was ever loaded (a list
/// loaded empty is not a list never loaded); they are apart from `content_tags` and
/// `content_authors`, which hold only what books mention.
///
/// A book keeps `relations_known` as 0 until a response
/// carried its authors, tags and sensitive content; `last_accessed_at` is what the eviction of
/// #547 reads.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: "CREATE TABLE content_books (\
              id TEXT PRIMARY KEY, \
              title TEXT NOT NULL, \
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
              last_accessed_at INTEGER NOT NULL); \
          CREATE INDEX content_books_created_at ON content_books (created_at); \
          CREATE TABLE content_authors (id TEXT PRIMARY KEY, name TEXT NOT NULL); \
          CREATE TABLE content_tags (id TEXT PRIMARY KEY, name TEXT NOT NULL); \
          CREATE TABLE content_book_authors (\
              book_id TEXT NOT NULL REFERENCES content_books (id) ON DELETE CASCADE, \
              author_id TEXT NOT NULL REFERENCES content_authors (id) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              PRIMARY KEY (book_id, author_id)); \
          CREATE INDEX content_book_authors_author ON content_book_authors (author_id); \
          CREATE TABLE content_book_tags (\
              book_id TEXT NOT NULL REFERENCES content_books (id) ON DELETE CASCADE, \
              tag_id TEXT NOT NULL REFERENCES content_tags (id) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              PRIMARY KEY (book_id, tag_id)); \
          CREATE INDEX content_book_tags_tag ON content_book_tags (tag_id); \
          CREATE TABLE content_book_sensitive_content (\
              book_id TEXT NOT NULL REFERENCES content_books (id) ON DELETE CASCADE, \
              name TEXT NOT NULL, \
              PRIMARY KEY (book_id, name));",
    },
    super::chapter_cache::MIGRATION,
    Migration {
        version: 3,
        sql: "CREATE TABLE content_tag_list (\
              id TEXT PRIMARY KEY, \
              name TEXT NOT NULL, \
              position INTEGER NOT NULL); \
          CREATE TABLE content_author_list (\
              id TEXT PRIMARY KEY, \
              name TEXT NOT NULL, \
              position INTEGER NOT NULL); \
          CREATE TABLE content_list_loads (\
              list TEXT PRIMARY KEY, \
              cached_at INTEGER NOT NULL);",
    },
];

/// The cached books, and the session a write is checked against.
#[derive(Debug, Clone)]
pub(super) struct Cache {
    database: Arc<Database>,
    session: Arc<Session>,
}

impl Cache {
    pub(super) const fn new(database: Arc<Database>, session: Arc<Session>) -> Self {
        Self { database, session }
    }

    /// The scope of the session now, read when a request starts.
    pub(super) fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    /// The cached book.
    pub(super) fn read_book(&self, book: &BookId) -> Result<Option<Book>, CacheError> {
        let connection = self.database.connection();
        let found = rows::read(&connection, book);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    /// The cached answer to `query`, `None` when no book is cached.
    pub(super) fn read_page(&self, query: &ListQuery) -> Result<Option<BookPage>, CacheError> {
        let connection = self.database.connection();
        let found = rows::page(&connection, query);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    /// Writes the books of a page in one transaction, while `scope` is the session's.
    pub(super) fn store_page(
        &self,
        scope: &RequestScope,
        page: &BookPage,
    ) -> Result<(), CacheError> {
        self.store(scope, &page.books)
    }

    /// Writes a book, while `scope` is the session's.
    pub(super) fn store_book(&self, scope: &RequestScope, book: &Book) -> Result<(), CacheError> {
        self.store(scope, std::slice::from_ref(book))
    }

    /// A response of a session that has moved on is not cached: the check runs with the store
    /// locked, as the write does.
    fn store(&self, scope: &RequestScope, books: &[Book]) -> Result<(), CacheError> {
        let connection = self.database.connection();
        let current = scope.is_current(&self.session.scope());
        let written = current.then(|| write_all(&connection, books)).transpose();
        drop(connection);
        written.map(drop).map_err(|cause| failed(&cause))
    }
}

fn write_all(connection: &Connection, books: &[Book]) -> rusqlite::Result<()> {
    let transaction = connection.unchecked_transaction()?;
    for book in books {
        rows::write(&transaction, book)?;
    }
    transaction.commit()
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the books cache failed");
    CacheError
}
