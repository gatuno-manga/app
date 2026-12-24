//! The rows of the cached chapters and manifests.

use gatuno_core::{BookId, ChapterId};
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row, named_params};

use super::cursor;
use super::wire::{cover_of, cover_text};
use crate::domain::{
    Chapter, ChapterContent, ChapterKind, ChapterPage, ChapterQuery, DocumentFormat, Manifest,
    Neighbours, Order, PageImage, ScrapingStatus, TextFormat, Unfinished,
};

const COLUMNS: &str = "id, book_id, title, chapter_index, language_code, content_type, \
     scraping_status, neighbours_known, previous_id, next_id";

/// A list item keeps the neighbours a response of the chapter itself gave.
const UPSERT_ITEM: &str = "INSERT INTO content_chapters (id, book_id, title, chapter_index, \
     language_code, content_type, scraping_status, cached_at, last_accessed_at) \
     VALUES (:id, :book_id, :title, :index, :language, :type, :status, unixepoch(), unixepoch()) \
     ON CONFLICT (id) DO UPDATE SET book_id = excluded.book_id, title = excluded.title, \
     chapter_index = excluded.chapter_index, language_code = excluded.language_code, \
     content_type = excluded.content_type, scraping_status = excluded.scraping_status, \
     cached_at = excluded.cached_at, last_accessed_at = excluded.last_accessed_at";

const UPSERT_FULL: &str = "INSERT INTO content_chapters (id, book_id, title, chapter_index, \
     language_code, content_type, scraping_status, neighbours_known, previous_id, next_id, \
     cached_at, last_accessed_at) \
     VALUES (:id, :book_id, :title, :index, :language, :type, :status, :known, :previous, :next, \
     unixepoch(), unixepoch()) \
     ON CONFLICT (id) DO UPDATE SET book_id = excluded.book_id, title = excluded.title, \
     chapter_index = excluded.chapter_index, language_code = excluded.language_code, \
     content_type = excluded.content_type, scraping_status = excluded.scraping_status, \
     neighbours_known = excluded.neighbours_known, previous_id = excluded.previous_id, \
     next_id = excluded.next_id, cached_at = excluded.cached_at, \
     last_accessed_at = excluded.last_accessed_at";

/// What the cache writes in one transaction.
pub(super) trait Persist {
    /// Writes the value.
    fn persist(&self, connection: &Connection) -> rusqlite::Result<()>;
}

/// A fetched page of the list of a book.
pub(super) struct Listing<'page> {
    book: &'page BookId,
    page: &'page ChapterPage,
}

impl<'page> Listing<'page> {
    pub(super) const fn new(book: &'page BookId, page: &'page ChapterPage) -> Self {
        Self { book, page }
    }
}

impl Persist for Listing<'_> {
    fn persist(&self, connection: &Connection) -> rusqlite::Result<()> {
        write_page(connection, self.book, self.page)
    }
}

impl Persist for Manifest {
    fn persist(&self, connection: &Connection) -> rusqlite::Result<()> {
        write_manifest(connection, self)
    }
}

/// Whether the book is in the cache. A chapter row has a foreign key to its book row (and goes
/// with it), so a chapter is written only when this is true; otherwise the write is skipped, not
/// failed, and the fetched answer is still returned to the caller.
fn book_cached(connection: &Connection, book: &BookId) -> rusqlite::Result<bool> {
    let cached: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM content_books WHERE id = ?1)",
        [book.as_str()],
        |row| row.get(0),
    )?;
    if !cached {
        note_skipped(book);
    }
    Ok(cached)
}

/// Notes that chapters were not written because their book is not cached.
fn note_skipped(book: &BookId) {
    tracing::debug!(%book, "chapters not cached: the book is not");
}

/// Writes a fetched page of the list of a book, and marks the list as opened.
fn write_page(connection: &Connection, book: &BookId, page: &ChapterPage) -> rusqlite::Result<()> {
    if !book_cached(connection, book)? {
        return Ok(());
    }
    for chapter in &page.chapters {
        write_item(connection, chapter)?;
    }
    let languages = serde_json::to_string(&page.available_languages).unwrap_or_default();
    connection
        .execute(
            "INSERT INTO content_chapter_lists (book_id, available_languages, cached_at) \
             VALUES (?1, ?2, unixepoch()) ON CONFLICT (book_id) DO UPDATE SET \
             available_languages = excluded.available_languages, cached_at = excluded.cached_at",
            (book.as_str(), languages),
        )
        .map(drop)
}

fn write_item(connection: &Connection, chapter: &Chapter) -> rusqlite::Result<()> {
    connection
        .execute(
            UPSERT_ITEM,
            named_params! {
                ":id": chapter.chapter_id.as_str(),
                ":book_id": chapter.book_id.as_str(),
                ":title": chapter.title,
                ":index": chapter.index,
                ":language": chapter.language_code,
                ":type": chapter.kind.name(),
                ":status": chapter.status.map(ScrapingStatus::name),
            },
        )
        .map(drop)
}

/// Writes a chapter with its neighbours, and its manifest in place of the stored one.
fn write_full(connection: &Connection, chapter: &Chapter) -> rusqlite::Result<()> {
    let neighbours = chapter.neighbours.as_ref();
    connection.execute(
        UPSERT_FULL,
        named_params! {
            ":id": chapter.chapter_id.as_str(),
            ":book_id": chapter.book_id.as_str(),
            ":title": chapter.title,
            ":index": chapter.index,
            ":language": chapter.language_code,
            ":type": chapter.kind.name(),
            ":status": chapter.status.map(ScrapingStatus::name),
            ":known": i64::from(neighbours.is_some()),
            ":previous": neighbours.and_then(|found| found.previous.as_ref()).map(ChapterId::as_str),
            ":next": neighbours.and_then(|found| found.next.as_ref()).map(ChapterId::as_str),
        },
    )
    .map(drop)
}

fn write_manifest(connection: &Connection, manifest: &Manifest) -> rusqlite::Result<()> {
    if !book_cached(connection, &manifest.chapter.book_id)? {
        return Ok(());
    }
    let chapter = &manifest.chapter;
    write_full(connection, chapter)?;
    let key = chapter.chapter_id.as_str();
    connection.execute(
        "DELETE FROM content_manifest_pages WHERE chapter_id = ?1",
        [key],
    )?;
    connection.execute("DELETE FROM content_manifests WHERE chapter_id = ?1", [key])?;
    write_content(connection, key, &manifest.content)
}

fn write_content(
    connection: &Connection,
    key: &str,
    content: &ChapterContent,
) -> rusqlite::Result<()> {
    let stored = Stored::of(content);
    connection.execute(
        "INSERT INTO content_manifests (chapter_id, kind, unfinished, text_format, text_content, \
         document_format, document_url, document_size_bytes, cached_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, unixepoch())",
        (
            key,
            &stored.kind,
            &stored.unfinished,
            &stored.text_format,
            &stored.text,
            &stored.document_format,
            &stored.document_url,
            stored.document_size,
        ),
    )?;
    match content {
        ChapterContent::Images { pages } => write_pages(connection, key, pages),
        _ => Ok(()),
    }
}

fn write_pages(connection: &Connection, key: &str, pages: &[PageImage]) -> rusqlite::Result<()> {
    for (position, page) in pages.iter().enumerate() {
        let position = i64::try_from(position).unwrap_or(i64::MAX);
        let metadata = page.metadata.as_ref().and_then(cover_text);
        connection.execute(
            "INSERT INTO content_manifest_pages (chapter_id, position, page_index, url, metadata) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            (key, position, page.index, &page.url, metadata),
        )?;
    }
    Ok(())
}

/// A row that holds text this crate does not write.
struct BadRow;

/// The neighbours a row holds: none until a response of the chapter itself gave them.
fn neighbours_of(row: &Row<'_>) -> rusqlite::Result<Result<Option<Neighbours>, BadRow>> {
    let known: i64 = row.get("neighbours_known")?;
    let previous: Option<String> = row.get("previous_id")?;
    let next: Option<String> = row.get("next_id")?;
    if known == 0 {
        return Ok(Ok(None));
    }
    let previous = previous.as_deref().map(ChapterId::new).transpose();
    let next = next.as_deref().map(ChapterId::new).transpose();
    Ok(previous
        .ok()
        .zip(next.ok())
        .map(|(previous, next)| Some(Neighbours { previous, next }))
        .ok_or(BadRow))
}

/// A row as a chapter. `None` when it holds a value this crate does not write.
fn read_row(row: &Row<'_>) -> rusqlite::Result<Option<Chapter>> {
    let chapter: String = row.get("id")?;
    let book: String = row.get("book_id")?;
    let kind: String = row.get("content_type")?;
    let status: Option<String> = row.get("scraping_status")?;
    let neighbours = neighbours_of(row)?;
    let (Ok(chapter_id), Ok(book_id), Some(kind), Ok(neighbours)) = (
        ChapterId::new(&chapter),
        BookId::new(&book),
        ChapterKind::from_name(&kind),
        neighbours,
    ) else {
        return Ok(None);
    };
    Ok(Some(Chapter {
        chapter_id,
        book_id,
        title: row.get("title")?,
        index: row.get("chapter_index")?,
        language_code: row.get("language_code")?,
        kind,
        status: status.as_deref().and_then(ScrapingStatus::from_name),
        neighbours,
    }))
}

/// The cached chapter, `None` when this device never saw it.
pub(super) fn chapter(
    connection: &Connection,
    chapter: &ChapterId,
) -> rusqlite::Result<Option<Chapter>> {
    let sql = format!("SELECT {COLUMNS} FROM content_chapters WHERE id = :id");
    let found = connection
        .query_row(&sql, named_params! {":id": chapter.as_str()}, read_row)
        .optional()?
        .flatten();
    if found.is_some() {
        touch(connection, chapter)?;
    }
    Ok(found)
}

fn touch(connection: &Connection, chapter: &ChapterId) -> rusqlite::Result<()> {
    connection
        .execute(
            "UPDATE content_chapters SET last_accessed_at = unixepoch() WHERE id = ?1",
            [chapter.as_str()],
        )
        .map(drop)
}

/// The cached chapters of a book, ascending by index.
pub(super) fn of_book(connection: &Connection, book: &BookId) -> rusqlite::Result<Vec<Chapter>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM content_chapters WHERE book_id = ?1 \
         ORDER BY chapter_index, language_code, id"
    );
    let mut statement = connection.prepare(&sql)?;
    let found = statement
        .query_map([book.as_str()], read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found.into_iter().flatten().collect())
}

/// The page of the cached list that answers `query`; `None` when the book's list was never
/// opened, so that "nothing saved" is told from "no chapters".
pub(super) fn page(
    connection: &Connection,
    query: &ChapterQuery,
) -> rusqlite::Result<Option<ChapterPage>> {
    let languages: Option<String> = connection
        .query_row(
            "SELECT available_languages FROM content_chapter_lists WHERE book_id = ?1",
            [query.book.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(languages) = languages else {
        return Ok(None);
    };
    let limit = usize::try_from(query.limit.max(1)).unwrap_or(usize::MAX);
    let mut chapters = after_cursor(connection, query)?;
    let has_next_page = chapters.len() > limit;
    chapters.truncate(limit);
    let next_cursor = chapters
        .last()
        .filter(|_| has_next_page)
        .map(|last| cursor::encode(last.index));
    Ok(Some(ChapterPage {
        chapters,
        next_cursor,
        available_languages: serde_json::from_str(&languages).unwrap_or_default(),
    }))
}

/// One chapter more than the page holds, past the cursor, in the order asked for.
fn after_cursor(connection: &Connection, query: &ChapterQuery) -> rusqlite::Result<Vec<Chapter>> {
    let (compare, direction) = match query.order {
        Order::Asc => (">", "ASC"),
        Order::Desc => ("<", "DESC"),
    };
    let after = query.cursor.as_deref().and_then(cursor::decode);
    let language = query.language_code.as_deref().filter(|code| *code != "all");
    let sql = format!(
        "SELECT {COLUMNS} FROM content_chapters WHERE book_id = ?1 \
         AND (?2 IS NULL OR language_code = ?2) \
         AND (?3 IS NULL OR chapter_index {compare} ?3) \
         ORDER BY chapter_index {direction}, language_code, id LIMIT ?4"
    );
    let mut statement = connection.prepare(&sql)?;
    let wanted = i64::from(query.limit.max(1)).saturating_add(1);
    let found = statement
        .query_map((query.book.as_str(), language, after, wanted), read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found.into_iter().flatten().collect())
}

/// The cached manifest with its chapter, `None` when none is stored.
pub(super) fn manifest(
    connection: &Connection,
    target: &ChapterId,
) -> rusqlite::Result<Option<Manifest>> {
    let Some(chapter) = chapter(connection, target)? else {
        return Ok(None);
    };
    let content = content_of(connection, target)?;
    Ok(content.map(|content| Manifest { chapter, content }))
}

fn content_of(
    connection: &Connection,
    target: &ChapterId,
) -> rusqlite::Result<Option<ChapterContent>> {
    let Some(stored) = stored_of(connection, target)? else {
        return Ok(None);
    };
    if stored.kind == "images" {
        return Ok(Some(ChapterContent::Images {
            pages: pages_of(connection, target)?,
        }));
    }
    Ok(stored.content())
}

fn stored_of(connection: &Connection, target: &ChapterId) -> rusqlite::Result<Option<Stored>> {
    connection
        .query_row(
            "SELECT kind, unfinished, text_format, text_content, document_format, document_url, \
             document_size_bytes FROM content_manifests WHERE chapter_id = ?1",
            [target.as_str()],
            |row| {
                Ok(Stored {
                    kind: row.get(0)?,
                    unfinished: row.get(1)?,
                    text_format: row.get(2)?,
                    text: row.get(3)?,
                    document_format: row.get(4)?,
                    document_url: row.get(5)?,
                    document_size: row.get(6)?,
                })
            },
        )
        .optional()
}

const fn unfinished_name(state: Unfinished) -> &'static str {
    match state {
        Unfinished::Processing => "processing",
        Unfinished::Failed => "failed",
    }
}

struct Stored {
    kind: String,
    unfinished: Option<String>,
    text_format: Option<String>,
    text: Option<String>,
    document_format: Option<String>,
    document_url: Option<String>,
    document_size: Option<i64>,
}

impl Stored {
    /// The columns of a content.
    fn of(content: &ChapterContent) -> Self {
        let mut stored = Self::empty("images");
        match content {
            ChapterContent::Images { .. } => (),
            ChapterContent::Document {
                format,
                url,
                size_bytes,
            } => stored.document((*format, url, *size_bytes)),
            ChapterContent::Text { format, content } => stored.text(*format, content),
            ChapterContent::NotReady(state) => stored.not_ready(*state),
        }
        stored
    }

    fn empty(kind: &str) -> Self {
        Self {
            kind: kind.to_owned(),
            unfinished: None,
            text_format: None,
            text: None,
            document_format: None,
            document_url: None,
            document_size: None,
        }
    }

    fn document(&mut self, found: (DocumentFormat, &str, Option<u64>)) {
        let (format, url, size) = found;
        "document".clone_into(&mut self.kind);
        self.document_format = Some(format.name().to_owned());
        self.document_url = Some(url.to_owned());
        self.document_size = size.map(|bytes| i64::try_from(bytes).unwrap_or(i64::MAX));
    }

    fn text(&mut self, format: TextFormat, content: &str) {
        "text".clone_into(&mut self.kind);
        self.text_format = Some(format.name().to_owned());
        self.text = Some(content.to_owned());
    }

    fn not_ready(&mut self, state: Unfinished) {
        "not_ready".clone_into(&mut self.kind);
        self.unfinished = Some(unfinished_name(state).to_owned());
    }

    /// The content of a stored kind that is not images. `None` for a row this crate did not
    /// write.
    fn content(self) -> Option<ChapterContent> {
        match self.kind.as_str() {
            "document" => Some(ChapterContent::Document {
                format: DocumentFormat::from_name(self.document_format.as_deref()?)?,
                url: self.document_url?,
                size_bytes: self.document_size.and_then(|size| u64::try_from(size).ok()),
            }),
            "text" => Some(ChapterContent::Text {
                format: TextFormat::from_name(self.text_format.as_deref()?)?,
                content: self.text?,
            }),
            "not_ready" => match self.unfinished.as_deref()? {
                "processing" => Some(ChapterContent::NotReady(Unfinished::Processing)),
                "failed" => Some(ChapterContent::NotReady(Unfinished::Failed)),
                _ => None,
            },
            _ => None,
        }
    }
}

fn pages_of(connection: &Connection, chapter: &ChapterId) -> rusqlite::Result<Vec<PageImage>> {
    let mut statement = connection.prepare(
        "SELECT page_index, url, metadata FROM content_manifest_pages \
         WHERE chapter_id = ?1 ORDER BY position",
    )?;
    let pages = statement.query_map([chapter.as_str()], |row| {
        let metadata: Option<String> = row.get(2)?;
        Ok(PageImage {
            index: row.get(0)?,
            url: row.get(1)?,
            metadata: metadata.as_deref().and_then(cover_of),
        })
    })?;
    pages.collect()
}
