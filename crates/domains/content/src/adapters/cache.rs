//! The cached books: the tables of the crate's own migration set, and the reads and writes
//! over them. Everything lives in the store, so a server change removes it with no code here.

use std::sync::Arc;

use gatuno_core::{BookId, RequestScope};
use gatuno_session::Session;
use gatuno_store::rusqlite;
use gatuno_store::{Database, Migration};

use super::owner::{OwnedRows, Shelf};
use super::rows::{self, Answer};
use crate::domain::{Book, BookFace, BookPage, CacheError, ListQuery};

/// The migrations of the crate's set.
///
/// Version 3 is the tag list and the author list, each a
/// whole answer replaced as one, with `content_list_loads` saying which was ever loaded (a list
/// loaded empty is not a list never loaded); they are apart from `content_tags` and
/// `content_authors`, which hold only what books mention.
///
/// Version 4 adds `title_folded`, the title lowercased with Unicode rules by `rows::write`, which
/// the search and the title order read (SQLite `lower()` folds ASCII only); existing rows get the
/// ASCII fold until the server sends the book again.
///
/// Version 5 gives every row its owner, the user it was stored for (#804).
///
/// Version 6 adds the read mark of the server to a chapter (#950).
///
/// Version 7 keeps the scan groups of a manifest (#956).
///
/// Version 8 keeps what the list says of reading a book (#952).
///
/// Version 9 keeps which request said it (#487).
///
/// Version 10 keeps the original language of a book (#1040).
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
    Migration {
        version: 4,
        sql: "ALTER TABLE content_books ADD COLUMN title_folded TEXT NOT NULL DEFAULT ''; \
          UPDATE content_books SET title_folded = lower(title);",
    },
    super::owner_migration::MIGRATION,
    super::chapter_cache::READ_MIGRATION,
    super::scan_groups::MIGRATION,
    super::standing::MIGRATION,
    super::standing::ASKED_MIGRATION,
    Migration {
        version: 10,
        sql: "ALTER TABLE content_books ADD COLUMN original_language TEXT;",
    },
    super::chapter_cache::LANGUAGE_MIGRATION,
];

/// A request for books that is about to be sent.
#[derive(Debug, Clone)]
pub(super) struct Request {
    /// The session it starts in.
    pub(super) scope: RequestScope,
    /// Its place among the requests for books, see `list_requests`.
    number: u64,
}

/// The cached books of the user of the session.
#[derive(Debug, Clone)]
pub(super) struct Cache {
    rows: OwnedRows,
}

impl Cache {
    pub(super) const fn new(database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            rows: OwnedRows::new(database, session),
        }
    }

    /// The scope of the session now, read when a request starts.
    pub(super) fn scope(&self) -> RequestScope {
        self.rows.scope()
    }

    /// The scope and the number of a request, taken before it is sent. A number that cannot be
    /// counted is 0, which is older than anything.
    pub(super) fn request(&self) -> Request {
        let numbered = self.rows.number_request();
        Request {
            scope: self.scope(),
            number: numbered.map_err(|cause| failed(&cause)).unwrap_or(0),
        }
    }

    /// The cached book, for a call that asks the cache alone.
    pub(super) fn read_book(&self, book: &BookId) -> Result<Option<Book>, CacheError> {
        let found = self.rows.read(|shelf| rows::read(shelf, book));
        found.map_err(|cause| failed(&cause))
    }

    /// What a list shows of the cached ones of `books`, in one query.
    pub(super) fn faces(&self, books: &[BookId]) -> Result<Vec<BookFace>, CacheError> {
        let found = self.rows.read(|shelf| rows::faces(shelf, books));
        found.map_err(|cause| failed(&cause))
    }

    /// The cached book, for a request that started in `scope`.
    pub(super) fn book_for(
        &self,
        scope: &RequestScope,
        book: &BookId,
    ) -> Result<Option<Book>, CacheError> {
        let found = self.rows.read_for(scope, |shelf| rows::read(shelf, book));
        found.map_err(|cause| failed(&cause))
    }

    /// The cached ones of `books`, in that order, for a request that started in `scope`; `None`
    /// when none is cached.
    pub(super) fn books_for(
        &self,
        scope: &RequestScope,
        books: &[BookId],
    ) -> Result<Option<Vec<Book>>, CacheError> {
        let found = self.rows.read_for(scope, |shelf| read_all(shelf, books));
        found.map_err(|cause| failed(&cause))
    }

    /// The cached answer to `query`, asked in `scope`; `None` when no book is cached.
    pub(super) fn page_for(
        &self,
        scope: &RequestScope,
        query: &ListQuery,
    ) -> Result<Option<BookPage>, CacheError> {
        let found = self.rows.read_for(scope, |shelf| rows::page(shelf, query));
        found.map_err(|cause| failed(&cause))
    }

    /// Writes the books of a page in one transaction, while the scope of `request` is the
    /// session's.
    pub(super) fn store_page(&self, request: &Request, page: &BookPage) -> Result<(), CacheError> {
        self.store_listed(request, &page.books)
    }

    /// Writes the books of a list answer in one transaction, as [`Cache::store_page`] does.
    pub(super) fn store_listed(&self, request: &Request, books: &[Book]) -> Result<(), CacheError> {
        self.store(request, (books, Answer::List))
    }

    /// Writes the book of a details answer, as [`Cache::store_page`] does.
    pub(super) fn store_book(&self, request: &Request, book: &Book) -> Result<(), CacheError> {
        self.store(request, (std::slice::from_ref(book), Answer::Details))
    }

    /// `book`, answered by the details, with the cover the row has: the same file the lists show. A book whose row has no cover, or that has no row, stays as it is.
    pub(super) fn with_stored_cover(&self, scope: &RequestScope, book: Book) -> Book {
        let found = self
            .rows
            .read_for(scope, |shelf| rows::cover(shelf, &book.book_id));
        // A cache that cannot be read counts as nothing cached.
        match found.map_err(|cause| failed(&cause)) {
            Ok(Some((cover, cover_metadata))) => Book {
                cover: Some(cover),
                cover_metadata,
                ..book
            },
            Ok(None) | Err(CacheError) => book,
        }
    }

    fn store(&self, request: &Request, answered: (&[Book], Answer)) -> Result<(), CacheError> {
        let number = request.number;
        let written = self
            .rows
            .write(&request.scope, |shelf| write_all(shelf, answered, number));
        written.map_err(|cause| failed(&cause))
    }
}

fn read_all(shelf: Shelf<'_>, books: &[BookId]) -> rusqlite::Result<Option<Vec<Book>>> {
    let rows = books.iter().map(|book| rows::read(shelf, book));
    let found: Vec<Option<Book>> = rows.collect::<rusqlite::Result<_>>()?;
    let saved: Vec<Book> = found.into_iter().flatten().collect();
    Ok((!saved.is_empty()).then_some(saved))
}

fn write_all(
    shelf: Shelf<'_>,
    (books, answer): (&[Book], Answer),
    asked: u64,
) -> rusqlite::Result<()> {
    books
        .iter()
        .try_for_each(|book| rows::write(shelf, (book, answer, asked)))
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the books cache failed");
    CacheError
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gatuno_core::{BookId, Generation, RequestScope};
    use gatuno_store::Database;

    use super::super::scope_fixture::parts;
    use super::Cache;
    use crate::domain::{Book, BookPage, ListProgress};

    const BOOK: &str = "123e4567-e89b-12d3-a456-426614174001";

    fn book() -> Book {
        Book {
            book_id: BookId::new(BOOK).expect("id"),
            title: "Épée".to_owned(),
            description: None,
            cover: None,
            cover_metadata: None,
            book_type: None,
            publication: None,
            original_language: None,
            total_chapters: None,
            created_at: None,
            updated_at: None,
            relations: None,
            list_progress: ListProgress::default(),
        }
    }

    fn cache() -> (Cache, Arc<Database>) {
        let (database, session) = parts();
        (Cache::new(Arc::clone(&database), session), database)
    }

    fn cached(database: &Database) -> i64 {
        let connection = database.connection();
        let count =
            connection.query_row("SELECT COUNT(*) FROM content_books", [], |row| row.get(0));
        drop(connection);
        count.expect("count")
    }

    #[test]
    fn a_write_under_the_scope_the_request_started_in_is_stored() {
        let (cache, database) = cache();
        cache.store_book(&cache.request(), &book()).expect("write");
        assert_eq!(cached(&database), 1);
    }

    #[test]
    fn a_page_or_a_book_of_a_scope_that_moved_on_is_skipped_without_an_error() {
        let (cache, database) = cache();
        let scope = RequestScope::new(Generation::new(u64::MAX), None);
        assert!(!scope.is_current(&cache.scope()));
        let stale = super::Request { scope, number: 0 };
        let page = BookPage {
            books: vec![book()],
            hidden: 0,
            total: 1,
            page: 1,
            limit: 20,
            total_pages: 1,
        };
        assert_eq!(cache.store_book(&stale, &book()), Ok(()));
        assert_eq!(cache.store_page(&stale, &page), Ok(()));
        assert_eq!(cached(&database), 0);
    }
}
