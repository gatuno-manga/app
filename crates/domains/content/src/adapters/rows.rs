//! The rows of the cached books: writing a book with its relations, and reading it back.

use gatuno_core::BookId;
use gatuno_store::rusqlite::types::Value;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row, named_params};

use super::filter::{clause, ordering};
use super::wire::{cover_of, cover_text};
use crate::domain::{Book, BookPage, BookType, ListQuery, Named, Relations, Timestamp};

const UPSERT: &str = "INSERT INTO content_books (id, title, description, cover, cover_metadata, \
     type, publication, total_chapters, created_at, updated_at, cached_at, last_accessed_at, \
     title_folded) \
     VALUES (:id, :title, :description, :cover, :cover_metadata, :type, :publication, \
     :total_chapters, :created_at, :updated_at, unixepoch(), unixepoch(), :title_folded) \
     ON CONFLICT (id) DO UPDATE SET title = excluded.title, description = excluded.description, \
     title_folded = excluded.title_folded, \
     cover = excluded.cover, cover_metadata = excluded.cover_metadata, type = excluded.type, \
     publication = excluded.publication, total_chapters = excluded.total_chapters, \
     created_at = excluded.created_at, updated_at = excluded.updated_at, \
     cached_at = excluded.cached_at, last_accessed_at = excluded.last_accessed_at";

const COLUMNS: &str = "id, title, description, cover, cover_metadata, type, publication, \
     total_chapters, created_at, updated_at, relations_known";

/// Writes `book`. Its relations replace the stored ones only when it has them.
pub(super) fn write(connection: &Connection, book: &Book) -> rusqlite::Result<()> {
    let cover = book.cover_metadata.as_ref().and_then(cover_text);
    let values = named_params! {
        ":id": book.book_id.as_str(),
        ":title": book.title,
        ":title_folded": book.title.to_lowercase(),
        ":description": book.description,
        ":cover": book.cover,
        ":cover_metadata": cover,
        ":type": book.book_type.map(BookType::name),
        ":publication": book.publication,
        ":total_chapters": book.total_chapters,
        ":created_at": book.created_at.as_ref().map(Timestamp::as_str),
        ":updated_at": book.updated_at.as_ref().map(Timestamp::as_str),
    };
    connection.execute(UPSERT, values)?;
    book.relations.as_ref().map_or(Ok(()), |relations| {
        write_relations(connection, &book.book_id, relations)
    })
}

fn write_relations(
    connection: &Connection,
    book: &BookId,
    relations: &Relations,
) -> rusqlite::Result<()> {
    let key = book.as_str();
    for table in ["authors", "tags", "sensitive_content"] {
        let delete = format!("DELETE FROM content_book_{table} WHERE book_id = ?1");
        connection.execute(&delete, [key])?;
    }
    link(connection, (key, &AUTHORS), &relations.authors)?;
    link(connection, (key, &TAGS), &relations.tags)?;
    for name in &relations.sensitive_content {
        let insert = "INSERT OR IGNORE INTO content_book_sensitive_content (book_id, name) \
                      VALUES (?1, ?2)";
        connection.execute(insert, [key, name])?;
    }
    connection
        .execute(
            "UPDATE content_books SET relations_known = 1 WHERE id = ?1",
            [key],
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
    join: "INSERT OR IGNORE INTO content_book_authors (book_id, author_id, position) \
           VALUES (?1, ?2, ?3)",
    read: "SELECT item.id, item.name FROM content_book_authors AS link \
           JOIN content_authors AS item ON item.id = link.author_id \
           WHERE link.book_id = ?1 ORDER BY link.position",
};

const TAGS: Kind = Kind {
    entity: "INSERT INTO content_tags (id, name) VALUES (?1, ?2) \
             ON CONFLICT (id) DO UPDATE SET name = excluded.name",
    join: "INSERT OR IGNORE INTO content_book_tags (book_id, tag_id, position) \
           VALUES (?1, ?2, ?3)",
    read: "SELECT item.id, item.name FROM content_book_tags AS link \
           JOIN content_tags AS item ON item.id = link.tag_id \
           WHERE link.book_id = ?1 ORDER BY link.position",
};

fn link(connection: &Connection, target: (&str, &Kind), items: &[Named]) -> rusqlite::Result<()> {
    let (book, kind) = target;
    for (index, item) in items.iter().enumerate() {
        let position = i64::try_from(index).unwrap_or(i64::MAX);
        connection.execute(kind.entity, [&item.identifier, &item.name])?;
        connection.execute(kind.join, (book, &item.identifier, position))?;
    }
    Ok(())
}

fn named_of(connection: &Connection, book: &str, kind: &Kind) -> rusqlite::Result<Vec<Named>> {
    let mut statement = connection.prepare(kind.read)?;
    let rows = statement.query_map([book], |row| {
        Ok(Named {
            identifier: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    rows.collect()
}

fn relations_of(connection: &Connection, book: &str) -> rusqlite::Result<Relations> {
    let mut statement = connection.prepare(
        "SELECT name FROM content_book_sensitive_content WHERE book_id = ?1 ORDER BY name",
    )?;
    let names = statement.query_map([book], |row| row.get(0))?;
    Ok(Relations {
        authors: named_of(connection, book, &AUTHORS)?,
        tags: named_of(connection, book, &TAGS)?,
        sensitive_content: names.collect::<rusqlite::Result<_>>()?,
    })
}

/// A row as a book without its relations, and whether they are known. `None` when the id is not
/// one this crate writes.
fn read_row(row: &Row<'_>) -> rusqlite::Result<Option<(Book, bool)>> {
    let text: String = row.get("id")?;
    let cover: Option<String> = row.get("cover_metadata")?;
    let kind: Option<String> = row.get("type")?;
    let known: i64 = row.get("relations_known")?;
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
        total_chapters: row.get("total_chapters")?,
        created_at: row
            .get::<_, Option<String>>("created_at")?
            .map(Timestamp::new),
        updated_at: row
            .get::<_, Option<String>>("updated_at")?
            .map(Timestamp::new),
        relations: None,
    };
    Ok(Some((book, known != 0)))
}

/// A book with its relations, when they are known. Marking it as read is the caller's.
fn complete(connection: &Connection, found: (Book, bool)) -> rusqlite::Result<Book> {
    let (mut book, known) = found;
    if known {
        book.relations = Some(relations_of(connection, book.book_id.as_str())?);
    }
    Ok(book)
}

/// How many ids one `UPDATE` marks as read, under SQLite's limit on bound values.
const TOUCH_BATCH: usize = 500;

/// Marks the books as read just now, in as few statements as the limit on bound values allows.
fn touch(connection: &Connection, books: &[Book]) -> rusqlite::Result<()> {
    for batch in books.chunks(TOUCH_BATCH) {
        let marks = vec!["?"; batch.len()].join(", ");
        let sql = format!(
            "UPDATE content_books SET last_accessed_at = unixepoch() WHERE id IN ({marks})"
        );
        let ids = batch.iter().map(|book| book.book_id.as_str());
        connection.execute(&sql, rusqlite::params_from_iter(ids))?;
    }
    Ok(())
}

/// The cached book, `None` when this device never saw it.
pub(super) fn read(connection: &Connection, book: &BookId) -> rusqlite::Result<Option<Book>> {
    let sql = format!("SELECT {COLUMNS} FROM content_books WHERE id = :id");
    let found = connection
        .query_row(&sql, named_params! {":id": book.as_str()}, read_row)
        .optional()?;
    let book = found
        .flatten()
        .map(|row| complete(connection, row))
        .transpose()?;
    if let Some(found) = &book {
        touch(connection, std::slice::from_ref(found))?;
    }
    Ok(book)
}

/// The page of the cached books that match `query`, with the local totals. `None` when no book
/// is cached at all, so that "nothing saved" is told from "no match".
pub(super) fn page(
    connection: &Connection,
    query: &ListQuery,
) -> rusqlite::Result<Option<BookPage>> {
    let any = connection.query_row("SELECT EXISTS (SELECT 1 FROM content_books)", [], |row| {
        row.get::<_, i64>(0)
    })?;
    if any == 0 {
        return Ok(None);
    }
    let filter = clause(query);
    let count = format!("SELECT COUNT(*) FROM content_books WHERE {}", filter.sql());
    let total: i64 =
        connection.query_row(&count, rusqlite::params_from_iter(filter.values()), |row| {
            row.get(0)
        })?;
    let books = rows_of(connection, query)?;
    let total = u32::try_from(total).unwrap_or(u32::MAX);
    Ok(Some(BookPage {
        books,
        total,
        page: query.page.max(1),
        limit: query.effective_limit(),
        total_pages: total.div_ceil(query.effective_limit()),
    }))
}

fn rows_of(connection: &Connection, query: &ListQuery) -> rusqlite::Result<Vec<Book>> {
    let filter = clause(query);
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
    let mut statement = connection.prepare(&sql)?;
    let found = statement
        .query_map(rusqlite::params_from_iter(values), read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let books = found
        .into_iter()
        .flatten()
        .map(|row| complete(connection, row))
        .collect::<rusqlite::Result<Vec<_>>>()?;
    touch(connection, &books)?;
    Ok(books)
}
