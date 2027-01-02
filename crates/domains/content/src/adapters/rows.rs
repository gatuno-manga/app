//! The rows of the cached books of one owner: writing a book with its relations, and reading it
//! back.

use gatuno_core::BookId;
use gatuno_store::rusqlite::types::Value;
use gatuno_store::rusqlite::{self, OptionalExtension, Row, named_params};

use super::filter::{clause, ordering};
use super::owner::Shelf;
use super::standing::{keep_list_progress, of_row};
use super::wire::{cover_of, cover_text};
use crate::domain::{
    Book, BookFace, BookPage, BookType, CoverMetadata, ListQuery, Named, Relations, Timestamp,
};

const UPSERT: &str = "INSERT INTO content_books (owner, id, title, description, cover, cover_metadata, \
     type, publication, original_language, total_chapters, created_at, updated_at, cached_at, last_accessed_at, \
     title_folded) \
     VALUES (:owner, :id, :title, :description, :cover, :cover_metadata, :type, :publication, \
     :original_language, :total_chapters, :created_at, :updated_at, unixepoch(), unixepoch(), :title_folded) \
     ON CONFLICT (owner, id) DO UPDATE SET title = excluded.title, description = excluded.description, \
     title_folded = excluded.title_folded, \
     cover = CASE WHEN :keep_cover AND excluded.cover IS NOT NULL AND content_books.cover <> '' \
         THEN content_books.cover ELSE excluded.cover END, \
     cover_metadata = CASE WHEN :keep_cover AND excluded.cover IS NOT NULL \
         AND content_books.cover <> '' \
         THEN content_books.cover_metadata ELSE excluded.cover_metadata END, type = excluded.type, \
     publication = excluded.publication, original_language = excluded.original_language, \
     total_chapters = excluded.total_chapters, \
     created_at = excluded.created_at, updated_at = excluded.updated_at, \
     cached_at = excluded.cached_at, last_accessed_at = excluded.last_accessed_at";

/// `?2` is a JSON array of ids, so that one statement serves any number of them.
const FACES: &str = "SELECT id, title, NULLIF(cover, ''), total_chapters FROM content_books \
     WHERE owner = ?1 AND id IN (SELECT value FROM json_each(?2))";

/// What a list shows of each of `books` the owner has. It does not read their relations.
pub(super) fn faces(shelf: Shelf<'_>, books: &[BookId]) -> rusqlite::Result<Vec<BookFace>> {
    let ids: Vec<&str> = books.iter().map(BookId::as_str).collect();
    let wanted = serde_json::Value::from(ids).to_string();
    let mut statement = shelf.connection.prepare_cached(FACES)?;
    let found = statement.query_map((shelf.owner, wanted), face)?;
    found.filter_map(Result::transpose).collect()
}

fn face(row: &Row<'_>) -> rusqlite::Result<Option<BookFace>> {
    let (title, cover, total_chapters) = (row.get(1)?, row.get(2)?, row.get(3)?);
    let book = BookId::new(&row.get::<_, String>(0)?).ok();
    Ok(book.map(|book_id| BookFace {
        book_id,
        title,
        cover,
        total_chapters,
    }))
}

const COLUMNS: &str = "id, title, description, cover, cover_metadata, type, publication, \
     original_language, total_chapters, created_at, updated_at, relations_known, chapters_per_language, \
     reading_progress";

/// Which request a book came from, which says what its cover is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Answer {
    /// A list: the cover is the file to store.
    List,
    /// The details: the cover is the original. It is stored only for a book that has none, and
    /// the next list replaces it. No cover at all still removes the stored one.
    Details,
}

/// Writes `book`. Its relations replace the stored ones only when it has them, and its cover as
/// `answer` says. `asked` is the number of the request that brought it.
pub(super) fn write(
    shelf: Shelf<'_>,
    (book, answer, asked): (&Book, Answer, u64),
) -> rusqlite::Result<()> {
    let cover = book.cover_metadata.as_ref().and_then(cover_text);
    let values = named_params! {
        ":owner": shelf.owner,
        ":id": book.book_id.as_str(),
        ":title": book.title,
        ":title_folded": book.title.to_lowercase(),
        ":description": book.description,
        ":cover": book.cover,
        ":cover_metadata": cover,
        ":keep_cover": answer == Answer::Details,
        ":type": book.book_type.map(BookType::name),
        ":publication": book.publication,
        ":original_language": book.original_language,
        ":total_chapters": book.total_chapters,
        ":created_at": book.created_at.as_ref().map(Timestamp::as_str),
        ":updated_at": book.updated_at.as_ref().map(Timestamp::as_str),
    };
    shelf.connection.execute(UPSERT, values)?;
    keep_list_progress(shelf, (book, asked))?;
    book.relations.as_ref().map_or(Ok(()), |relations| {
        write_relations(shelf, &book.book_id, relations)
    })
}

fn write_relations(shelf: Shelf<'_>, book: &BookId, relations: &Relations) -> rusqlite::Result<()> {
    let (connection, owner, key) = (shelf.connection, shelf.owner, book.as_str());
    for table in ["authors", "tags", "sensitive_content"] {
        let delete = format!("DELETE FROM content_book_{table} WHERE owner = ?1 AND book_id = ?2");
        connection.execute(&delete, [owner, key])?;
    }
    link(shelf, (key, &AUTHORS), &relations.authors)?;
    link(shelf, (key, &TAGS), &relations.tags)?;
    for name in &relations.sensitive_content {
        let insert = "INSERT OR IGNORE INTO content_book_sensitive_content \
                      (owner, book_id, name) VALUES (?1, ?2, ?3)";
        connection.execute(insert, [owner, key, name])?;
    }
    connection
        .execute(
            "UPDATE content_books SET relations_known = 1 WHERE owner = ?1 AND id = ?2",
            [owner, key],
        )
        .map(drop)
}

/// The statements that save one kind of named relation.
struct Kind {
    entity: &'static str,
    join: &'static str,
    read: &'static str,
}

const AUTHORS: Kind = Kind {
    entity: "INSERT INTO content_authors (id, name) VALUES (?1, ?2) \
             ON CONFLICT (id) DO UPDATE SET name = excluded.name",
    join: "INSERT OR IGNORE INTO content_book_authors (owner, book_id, author_id, position) \
           VALUES (?1, ?2, ?3, ?4)",
    read: "SELECT item.id, item.name FROM content_book_authors AS link \
           JOIN content_authors AS item ON item.id = link.author_id \
           WHERE link.owner = ?1 AND link.book_id = ?2 ORDER BY link.position",
};

const TAGS: Kind = Kind {
    entity: "INSERT INTO content_tags (id, name) VALUES (?1, ?2) \
             ON CONFLICT (id) DO UPDATE SET name = excluded.name",
    join: "INSERT OR IGNORE INTO content_book_tags (owner, book_id, tag_id, position) \
           VALUES (?1, ?2, ?3, ?4)",
    read: "SELECT item.id, item.name FROM content_book_tags AS link \
           JOIN content_tags AS item ON item.id = link.tag_id \
           WHERE link.owner = ?1 AND link.book_id = ?2 ORDER BY link.position",
};

fn link(shelf: Shelf<'_>, target: (&str, &Kind), items: &[Named]) -> rusqlite::Result<()> {
    let (book, kind) = target;
    for (index, item) in items.iter().enumerate() {
        let position = i64::try_from(index).unwrap_or(i64::MAX);
        let joined = (shelf.owner, book, &item.identifier, position);
        shelf
            .connection
            .execute(kind.entity, [&item.identifier, &item.name])?;
        shelf.connection.execute(kind.join, joined)?;
    }
    Ok(())
}

fn named_of(shelf: Shelf<'_>, book: &str, kind: &Kind) -> rusqlite::Result<Vec<Named>> {
    let mut statement = shelf.connection.prepare(kind.read)?;
    let rows = statement.query_map([shelf.owner, book], |row| {
        Ok(Named {
            identifier: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    rows.collect()
}

fn relations_of(shelf: Shelf<'_>, book: &str) -> rusqlite::Result<Relations> {
    let mut statement = shelf.connection.prepare(
        "SELECT name FROM content_book_sensitive_content WHERE owner = ?1 AND book_id = ?2 \
         ORDER BY name",
    )?;
    let names = statement.query_map([shelf.owner, book], |row| row.get(0))?;
    Ok(Relations {
        authors: named_of(shelf, book, &AUTHORS)?,
        tags: named_of(shelf, book, &TAGS)?,
        sensitive_content: names.collect::<rusqlite::Result<_>>()?,
    })
}

/// A row as a book without its relations, and whether they are known. `None` when the id is not
/// one this crate writes.
fn read_row(row: &Row<'_>) -> rusqlite::Result<Option<(Book, bool)>> {
    let text: String = row.get("id")?;
    let cover: Option<String> = row.get("cover_metadata")?;
    let kind: Option<String> = row.get("type")?;
    let Ok(book_id) = BookId::new(&text) else {
        return Ok(None);
    };
    let book = Book {
        book_id,
        title: row.get("title")?,
        description: row.get("description")?,
        cover: row.get("cover")?,
        cover_metadata: cover.as_deref().and_then(cover_of),
        book_type: kind.as_deref().map(BookType::from_name),
        publication: row.get("publication")?,
        original_language: row.get("original_language")?,
        total_chapters: row.get("total_chapters")?,
        created_at: stamp(row, "created_at")?,
        updated_at: stamp(row, "updated_at")?,
        relations: None,
        list_progress: of_row(row)?,
    };
    Ok(Some((book, row.get::<_, i64>("relations_known")? != 0)))
}

fn stamp(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<Timestamp>> {
    let text: Option<String> = row.get(column)?;
    Ok(text.map(Timestamp::new))
}

/// The address of the stored cover and what is known of the file. `None` when the book has none.
pub(super) fn cover(
    shelf: Shelf<'_>,
    book: &BookId,
) -> rusqlite::Result<Option<(String, Option<CoverMetadata>)>> {
    let sql = "SELECT cover, cover_metadata FROM content_books \
               WHERE owner = ?1 AND id = ?2 AND cover <> ''";
    let found = shelf
        .connection
        .query_row(sql, [shelf.owner, book.as_str()], |row| {
            Ok((row.get(0)?, row.get::<_, Option<String>>(1)?))
        })
        .optional()?;
    Ok(found.map(|(url, text)| (url, text.as_deref().and_then(cover_of))))
}

/// A book with its relations, when they are known. Marking it as read is the caller's.
fn complete(shelf: Shelf<'_>, found: (Book, bool)) -> rusqlite::Result<Book> {
    let (mut book, known) = found;
    if known {
        book.relations = Some(relations_of(shelf, book.book_id.as_str())?);
    }
    Ok(book)
}

/// How many ids one `UPDATE` marks as read, under SQLite's limit on bound values.
const TOUCH_BATCH: usize = 500;

/// Marks the books as read just now, in as few statements as the limit on bound values allows.
fn touch(shelf: Shelf<'_>, books: &[Book]) -> rusqlite::Result<()> {
    for batch in books.chunks(TOUCH_BATCH) {
        let marks = vec!["?"; batch.len()].join(", ");
        let sql = format!(
            "UPDATE content_books SET last_accessed_at = unixepoch() \
             WHERE owner = ? AND id IN ({marks})"
        );
        let ids = batch.iter().map(|book| book.book_id.as_str());
        let values = std::iter::once(shelf.owner).chain(ids);
        shelf
            .connection
            .execute(&sql, rusqlite::params_from_iter(values))?;
    }
    Ok(())
}

/// The cached book, `None` when the owner never saw it on this device.
pub(super) fn read(shelf: Shelf<'_>, book: &BookId) -> rusqlite::Result<Option<Book>> {
    let sql = format!("SELECT {COLUMNS} FROM content_books WHERE owner = :owner AND id = :id");
    let values = named_params! {":owner": shelf.owner, ":id": book.as_str()};
    let found = shelf
        .connection
        .query_row(&sql, values, read_row)
        .optional()?;
    let book = found
        .flatten()
        .map(|row| complete(shelf, row))
        .transpose()?;
    if let Some(found) = &book {
        touch(shelf, std::slice::from_ref(found))?;
    }
    Ok(book)
}

/// The page of the cached books that match `query`, with the local totals. `None` when no book
/// of the owner is cached at all, so that "nothing saved" is told from "no match".
pub(super) fn page(shelf: Shelf<'_>, query: &ListQuery) -> rusqlite::Result<Option<BookPage>> {
    let connection = shelf.connection;
    let any = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM content_books WHERE owner = ?1)",
        [shelf.owner],
        |row| row.get::<_, i64>(0),
    )?;
    if any == 0 {
        return Ok(None);
    }
    let filter = clause(shelf.owner, query);
    let count = format!("SELECT COUNT(*) FROM content_books WHERE {}", filter.sql());
    let total: i64 =
        connection.query_row(&count, rusqlite::params_from_iter(filter.values()), |row| {
            row.get(0)
        })?;
    let books = rows_of(shelf, query)?;
    let total = u32::try_from(total).unwrap_or(u32::MAX);
    Ok(Some(BookPage {
        books,
        hidden: 0,
        total,
        page: query.page.max(1),
        limit: query.effective_limit(),
        total_pages: total.div_ceil(query.effective_limit()),
    }))
}

fn rows_of(shelf: Shelf<'_>, query: &ListQuery) -> rusqlite::Result<Vec<Book>> {
    let filter = clause(shelf.owner, query);
    let sql = format!(
        "SELECT {COLUMNS} FROM content_books WHERE {} ORDER BY {} LIMIT ? OFFSET ?",
        filter.sql(),
        ordering(query)
    );
    let skipped = query
        .page
        .max(1)
        .saturating_sub(1)
        .saturating_mul(query.effective_limit());
    let mut values = filter.values();
    values.push(Value::Integer(i64::from(query.effective_limit())));
    values.push(Value::Integer(i64::from(skipped)));
    let mut statement = shelf.connection.prepare(&sql)?;
    let found = statement
        .query_map(rusqlite::params_from_iter(values), read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let books = found
        .into_iter()
        .flatten()
        .map(|row| complete(shelf, row))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    touch(shelf, &books)?;
    Ok(books)
}
