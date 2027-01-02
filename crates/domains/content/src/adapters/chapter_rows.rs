//! The rows of the cached chapters and manifests of one owner.

use std::collections::HashSet;

use gatuno_core::{BookId, ChapterId};
use gatuno_store::rusqlite::{self, OptionalExtension, Row, named_params};

use super::cursor;
use super::owner::Shelf;
use super::scan_groups::{groups_of, groups_text};
use super::wire::{cover_of, cover_text};
use crate::domain::{
    Chapter, ChapterContent, ChapterKind, ChapterPage, ChapterQuery, DocumentFormat, Manifest,
    Neighbours, Order, PageImage, ScanGroup, ScrapingStatus, ServerRead, TextFormat, Unfinished,
};

/// The columns of a chapter. `scraping_status` is the word of the server as it came, and
/// `has_content` whether the stored manifest has something to open (`ChapterContent::has_some`):
/// together they are the status of the chapter.
const COLUMNS: &str = "id, book_id, title, chapter_index, language_code, content_type, \
     scraping_status, neighbours_known, previous_id, next_id, server_read, \
     EXISTS (SELECT 1 FROM content_manifests AS held \
     WHERE held.owner = content_chapters.owner AND held.chapter_id = content_chapters.id \
     AND (held.text_content <> '' OR held.document_url <> '' OR EXISTS (\
     SELECT 1 FROM content_manifest_pages AS page \
     WHERE page.owner = held.owner AND page.chapter_id = held.chapter_id))) AS has_content";

/// A list item keeps the neighbours a response of the chapter itself gave, and the last known read
/// mark when the list does not say it.
const UPSERT_ITEM: &str = "INSERT INTO content_chapters (owner, id, book_id, title, chapter_index, \
     language_code, content_type, scraping_status, server_read, cached_at, last_accessed_at) \
     VALUES (:owner, :id, :book_id, :title, :index, :language, :type, :status, :read, \
     unixepoch(), unixepoch()) \
     ON CONFLICT (owner, id) DO UPDATE SET book_id = excluded.book_id, title = excluded.title, \
     chapter_index = excluded.chapter_index, language_code = excluded.language_code, \
     content_type = excluded.content_type, scraping_status = excluded.scraping_status, \
     server_read = COALESCE(excluded.server_read, content_chapters.server_read), \
     cached_at = excluded.cached_at, last_accessed_at = excluded.last_accessed_at";

const UPSERT_FULL: &str = "INSERT INTO content_chapters (owner, id, book_id, title, chapter_index, \
     language_code, content_type, scraping_status, neighbours_known, previous_id, next_id, \
     cached_at, last_accessed_at) \
     VALUES (:owner, :id, :book_id, :title, :index, :language, :type, :status, :known, :previous, \
     :next, unixepoch(), unixepoch()) \
     ON CONFLICT (owner, id) DO UPDATE SET book_id = excluded.book_id, title = excluded.title, \
     chapter_index = excluded.chapter_index, language_code = excluded.language_code, \
     content_type = excluded.content_type, scraping_status = excluded.scraping_status, \
     neighbours_known = excluded.neighbours_known, previous_id = excluded.previous_id, \
     next_id = excluded.next_id, cached_at = excluded.cached_at, \
     last_accessed_at = excluded.last_accessed_at";

/// What the cache writes in one transaction.
pub(super) trait Persist {
    /// Writes the value.
    fn persist(&self, owned: Shelf<'_>) -> rusqlite::Result<()>;
}

/// A fetched page of the list of a book.
pub(super) struct Listing<'page> {
    query: &'page ChapterQuery,
    page: &'page ChapterPage,
}

impl<'page> Listing<'page> {
    pub(super) const fn new(query: &'page ChapterQuery, page: &'page ChapterPage) -> Self {
        Self { query, page }
    }
}

impl Persist for Listing<'_> {
    fn persist(&self, owned: Shelf<'_>) -> rusqlite::Result<()> {
        write_page(owned, self.query, self.page)
    }
}

/// Chapters asked for by their ids. Each is written as a list item is, which keeps what is
/// known of its neighbours and of its read mark.
pub(super) struct Several<'page>(pub(super) &'page [Chapter]);

impl Persist for Several<'_> {
    fn persist(&self, owned: Shelf<'_>) -> rusqlite::Result<()> {
        self.0
            .iter()
            .try_for_each(|chapter| write_listed(owned, chapter))
    }
}

/// Writes a chapter as a list item, when its book is cached.
fn write_listed(shelf: Shelf<'_>, chapter: &Chapter) -> rusqlite::Result<()> {
    if book_cached(shelf, &chapter.book_id)? {
        write_item(shelf, chapter)?;
    }
    Ok(())
}

impl Persist for Manifest {
    fn persist(&self, owned: Shelf<'_>) -> rusqlite::Result<()> {
        write_manifest(owned, self)
    }
}

/// Whether the book is in the cache of the owner. A chapter row has a foreign key to its book row
/// (and goes with it), so a chapter is written only when this is true; otherwise the write is
/// skipped, not failed, and the fetched answer is still returned to the caller.
fn book_cached(shelf: Shelf<'_>, book: &BookId) -> rusqlite::Result<bool> {
    let cached: bool = shelf.connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM content_books WHERE owner = ?1 AND id = ?2)",
        [shelf.owner, book.as_str()],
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
fn write_page(shelf: Shelf<'_>, query: &ChapterQuery, page: &ChapterPage) -> rusqlite::Result<()> {
    let book = &query.book;
    if !book_cached(shelf, book)? {
        return Ok(());
    }
    for chapter in &page.chapters {
        write_item(shelf, chapter)?;
    }
    forget_unlisted(shelf, query, page)?;
    let languages = serde_json::to_string(&page.available_languages).unwrap_or_default();
    shelf
        .connection
        .execute(
            "INSERT INTO content_chapter_lists (owner, book_id, available_languages, cached_at) \
             VALUES (?1, ?2, ?3, unixepoch()) ON CONFLICT (owner, book_id) DO UPDATE SET \
             available_languages = excluded.available_languages, cached_at = excluded.cached_at",
            (shelf.owner, book.as_str(), languages),
        )
        .map(drop)
}

/// The indexes a page of the server accounts for: every chapter of the list between them is in
/// it. `None` on a side is the end of the list on that side.
fn span(query: &ChapterQuery, page: &ChapterPage) -> Option<(Option<f64>, Option<f64>)> {
    let indexes = || page.chapters.iter().map(|each| each.index);
    let (from_start, to_end) = (query.cursor.is_none(), page.next_cursor.is_none());
    let (open_low, open_high) = match query.order {
        Order::Asc => (from_start, to_end),
        Order::Desc => (to_end, from_start),
    };
    let bound = |open: bool, found: Option<f64>| match (open, found) {
        (true, _) => Some(None),
        (false, found) => found.map(Some),
    };
    let low = bound(open_low, indexes().min_by(f64::total_cmp))?;
    let high = bound(open_high, indexes().max_by(f64::total_cmp))?;
    Some((low, high))
}

const FORGET: &str = "DELETE FROM content_chapters WHERE owner = ?1 AND book_id = ?2 \
     AND (?3 IS NULL OR language_code = ?3) \
     AND (?4 IS NULL OR chapter_index > ?4) AND (?5 IS NULL OR chapter_index < ?5) \
     AND id NOT IN (SELECT value FROM json_each(?6)) \
     AND NOT EXISTS (SELECT 1 FROM content_manifests AS held \
     WHERE held.owner = content_chapters.owner AND held.chapter_id = content_chapters.id)";

/// Removes the chapters a page of the server shows are gone: kept, within the indexes the page
/// accounts for, and not in it. One with stored content stays, so what was downloaded or read
/// still opens. A chapter at the first or last index of a page stays too: another of the same
/// index can be on the page beside it.
fn forget_unlisted(
    shelf: Shelf<'_>,
    query: &ChapterQuery,
    page: &ChapterPage,
) -> rusqlite::Result<()> {
    let Some((low, high)) = span(query, page) else {
        return Ok(());
    };
    let listed: Vec<&str> = page
        .chapters
        .iter()
        .map(|each| each.chapter_id.as_str())
        .collect();
    let listed = serde_json::to_string(&listed).unwrap_or_default();
    let language = cursor::language_of(query);
    let values = (
        shelf.owner,
        query.book.as_str(),
        language,
        low,
        high,
        listed,
    );
    shelf.connection.execute(FORGET, values).map(drop)
}

fn write_item(shelf: Shelf<'_>, chapter: &Chapter) -> rusqlite::Result<()> {
    shelf
        .connection
        .execute(
            UPSERT_ITEM,
            named_params! {
                ":owner": shelf.owner,
                ":id": chapter.chapter_id.as_str(),
                ":book_id": chapter.book_id.as_str(),
                ":title": chapter.title,
                ":index": chapter.index,
                ":language": chapter.language_code,
                ":type": chapter.kind.name(),
                ":status": chapter.status.map(ScrapingStatus::name),
                ":read": chapter.server_read.known(),
            },
        )
        .map(drop)
}

/// Writes a chapter with its neighbours.
fn write_full(shelf: Shelf<'_>, chapter: &Chapter) -> rusqlite::Result<()> {
    let neighbours = chapter.neighbours.as_ref();
    shelf.connection.execute(
        UPSERT_FULL,
        named_params! {
            ":owner": shelf.owner,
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

/// Writes a chapter and its manifest in place of the stored one. An answer with no content does
/// not replace a stored manifest that has some: a downloaded copy is opened with it.
fn write_manifest(shelf: Shelf<'_>, manifest: &Manifest) -> rusqlite::Result<()> {
    if !book_cached(shelf, &manifest.chapter.book_id)? {
        return Ok(());
    }
    let chapter = &manifest.chapter;
    write_full(shelf, chapter)?;
    if !manifest.content.has_some() && holds_content(shelf, &chapter.chapter_id)? {
        return Ok(());
    }
    let key = chapter.chapter_id.as_str();
    for table in ["content_manifest_pages", "content_manifests"] {
        let delete = format!("DELETE FROM {table} WHERE owner = ?1 AND chapter_id = ?2");
        shelf.connection.execute(&delete, [shelf.owner, key])?;
    }
    write_content(shelf, key, manifest)
}

fn write_content(shelf: Shelf<'_>, key: &str, manifest: &Manifest) -> rusqlite::Result<()> {
    let content = &manifest.content;
    let stored = Stored::of(content);
    shelf.connection.execute(
        "INSERT INTO content_manifests (owner, chapter_id, kind, unfinished, text_format, \
         text_content, document_format, document_url, document_size_bytes, scan_groups, \
         cached_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, unixepoch())",
        (
            shelf.owner,
            key,
            &stored.kind,
            &stored.unfinished,
            &stored.text_format,
            &stored.text,
            &stored.document_format,
            &stored.document_url,
            stored.document_size,
            groups_text(&manifest.scan_groups),
        ),
    )?;
    match content {
        ChapterContent::Images { pages } => write_pages(shelf, key, pages),
        _ => Ok(()),
    }
}

fn write_pages(shelf: Shelf<'_>, key: &str, pages: &[PageImage]) -> rusqlite::Result<()> {
    for (position, page) in pages.iter().enumerate() {
        let position = i64::try_from(position).unwrap_or(i64::MAX);
        let metadata = page.metadata.as_ref().and_then(cover_text);
        shelf.connection.execute(
            "INSERT INTO content_manifest_pages \
             (owner, chapter_id, position, page_index, url, metadata) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (shelf.owner, key, position, page.index, &page.url, metadata),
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

/// A row as a chapter, ready when its content is stored. `None` when it holds a value this crate
/// does not write.
fn read_row(row: &Row<'_>) -> rusqlite::Result<Option<Chapter>> {
    let has_content: bool = row.get("has_content")?;
    let found = as_listed(row)?;
    Ok(if has_content {
        found.map(Chapter::with_content)
    } else {
        found
    })
}

/// A row as the server described the chapter.
fn as_listed(row: &Row<'_>) -> rusqlite::Result<Option<Chapter>> {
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
        server_read: ServerRead::of(row.get("server_read")?),
    }))
}

/// Whether the owner has a manifest of the chapter with something to open.
pub(super) fn holds_content(shelf: Shelf<'_>, chapter: &ChapterId) -> rusqlite::Result<bool> {
    let sql = format!("SELECT {COLUMNS} FROM content_chapters WHERE owner = ?1 AND id = ?2");
    let mut statement = shelf.connection.prepare_cached(&sql)?;
    let found = statement
        .query_row([shelf.owner, chapter.as_str()], |row| {
            row.get("has_content")
        })
        .optional()?;
    Ok(found.unwrap_or(false))
}

/// The ids of the chapters of a book the server last said are read.
pub(super) fn marked_read(shelf: Shelf<'_>, book: &BookId) -> rusqlite::Result<HashSet<String>> {
    let mut statement = shelf.connection.prepare_cached(
        "SELECT id FROM content_chapters WHERE owner = ?1 AND book_id = ?2 AND server_read = 1",
    )?;
    let found = statement.query_map([shelf.owner, book.as_str()], |row| row.get(0))?;
    found.collect()
}

/// The cached chapter, `None` when the owner never saw it on this device.
pub(super) fn chapter(shelf: Shelf<'_>, chapter: &ChapterId) -> rusqlite::Result<Option<Chapter>> {
    let sql = format!("SELECT {COLUMNS} FROM content_chapters WHERE owner = :owner AND id = :id");
    let values = named_params! {":owner": shelf.owner, ":id": chapter.as_str()};
    let found = shelf
        .connection
        .query_row(&sql, values, read_row)
        .optional()?
        .flatten();
    if found.is_some() {
        touch(shelf, chapter)?;
    }
    Ok(found)
}

fn touch(shelf: Shelf<'_>, chapter: &ChapterId) -> rusqlite::Result<()> {
    shelf
        .connection
        .execute(
            "UPDATE content_chapters SET last_accessed_at = unixepoch() \
             WHERE owner = ?1 AND id = ?2",
            [shelf.owner, chapter.as_str()],
        )
        .map(drop)
}

/// The cached chapters of a book, ascending by index.
pub(super) fn of_book(shelf: Shelf<'_>, book: &BookId) -> rusqlite::Result<Vec<Chapter>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM content_chapters WHERE owner = ?1 AND book_id = ?2 \
         ORDER BY chapter_index, language_code, id"
    );
    let mut statement = shelf.connection.prepare(&sql)?;
    let found = statement
        .query_map([shelf.owner, book.as_str()], read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found.into_iter().flatten().collect())
}

/// The page of the cached list that answers `query`; `None` when the book's list was never
/// opened, so that "nothing saved" is told from "no chapters".
pub(super) fn page(
    shelf: Shelf<'_>,
    query: &ChapterQuery,
) -> rusqlite::Result<Option<ChapterPage>> {
    let languages: Option<String> = shelf
        .connection
        .query_row(
            "SELECT available_languages FROM content_chapter_lists \
             WHERE owner = ?1 AND book_id = ?2",
            [shelf.owner, query.book.as_str()],
            |row| row.get(0),
        )
        .optional()?;
    let Some(languages) = languages else {
        return Ok(None);
    };
    let limit = usize::try_from(query.limit.max(1)).unwrap_or(usize::MAX);
    let mut chapters = after_cursor(shelf, query)?;
    let has_next_page = chapters.len() > limit;
    chapters.truncate(limit);
    let next_cursor = chapters
        .last()
        .filter(|_| has_next_page)
        .map(|last| cursor::encode(query, last));
    Ok(Some(ChapterPage {
        chapters,
        next_cursor,
        available_languages: serde_json::from_str(&languages).unwrap_or_default(),
    }))
}

/// The values of the statement of [`after_cursor`].
fn page_values<'data>(
    shelf: Shelf<'data>,
    query: &'data ChapterQuery,
    after: Option<&'data cursor::Position>,
) -> impl rusqlite::Params + 'data {
    (
        shelf.owner,
        query.book.as_str(),
        cursor::language_of(query),
        after.map(|found| found.index),
        after.map(|found| &found.language_code),
        after.map(|found| &found.chapter_id),
        i64::from(query.limit.max(1)).saturating_add(1),
    )
}

/// One chapter more than the page holds, past the cursor, in the order asked for.
fn after_cursor(shelf: Shelf<'_>, query: &ChapterQuery) -> rusqlite::Result<Vec<Chapter>> {
    let (compare, direction) = match query.order {
        Order::Asc => (">", "ASC"),
        Order::Desc => ("<", "DESC"),
    };
    let after = query.cursor.as_deref().and_then(cursor::decode);
    let sql = format!(
        "SELECT {COLUMNS} FROM content_chapters WHERE owner = ?1 AND book_id = ?2 \
         AND (?3 IS NULL OR language_code = ?3) \
         AND (?4 IS NULL OR (chapter_index, language_code, id) {compare} (?4, ?5, ?6)) \
         ORDER BY chapter_index {direction}, language_code {direction}, id {direction} LIMIT ?7"
    );
    let mut statement = shelf.connection.prepare(&sql)?;
    let found = statement
        .query_map(page_values(shelf, query, after.as_ref()), read_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found.into_iter().flatten().collect())
}

/// The cached manifest with its chapter, `None` when none is stored.
pub(super) fn manifest(shelf: Shelf<'_>, target: &ChapterId) -> rusqlite::Result<Option<Manifest>> {
    let Some(chapter) = chapter(shelf, target)? else {
        return Ok(None);
    };
    let Some(content) = content_of(shelf, target)? else {
        return Ok(None);
    };
    Ok(Some(Manifest {
        chapter,
        content,
        scan_groups: stored_groups(shelf, target)?,
    }))
}

fn stored_groups(shelf: Shelf<'_>, target: &ChapterId) -> rusqlite::Result<Vec<ScanGroup>> {
    let stored: Option<String> = shelf.connection.query_row(
        "SELECT scan_groups FROM content_manifests WHERE owner = ?1 AND chapter_id = ?2",
        [shelf.owner, target.as_str()],
        |row| row.get(0),
    )?;
    Ok(groups_of(stored.as_deref()))
}

fn content_of(shelf: Shelf<'_>, target: &ChapterId) -> rusqlite::Result<Option<ChapterContent>> {
    let Some(stored) = stored_of(shelf, target)? else {
        return Ok(None);
    };
    if stored.kind == "images" {
        return Ok(Some(ChapterContent::Images {
            pages: pages_of(shelf, target)?,
        }));
    }
    Ok(stored.content())
}

fn stored_of(shelf: Shelf<'_>, target: &ChapterId) -> rusqlite::Result<Option<Stored>> {
    shelf
        .connection
        .query_row(
            "SELECT kind, unfinished, text_format, text_content, document_format, document_url, \
             document_size_bytes FROM content_manifests WHERE owner = ?1 AND chapter_id = ?2",
            [shelf.owner, target.as_str()],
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

fn pages_of(shelf: Shelf<'_>, chapter: &ChapterId) -> rusqlite::Result<Vec<PageImage>> {
    let mut statement = shelf.connection.prepare(
        "SELECT page_index, url, metadata FROM content_manifest_pages \
         WHERE owner = ?1 AND chapter_id = ?2 ORDER BY position",
    )?;
    let pages = statement.query_map([shelf.owner, chapter.as_str()], |row| {
        let metadata: Option<String> = row.get(2)?;
        Ok(PageImage {
            index: row.get(0)?,
            url: row.get(1)?,
            metadata: metadata.as_deref().and_then(cover_of),
        })
    })?;
    pages.collect()
}
