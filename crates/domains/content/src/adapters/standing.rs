//! What the cached rows say of the position in a book (#952): the two columns of the book row,
//! and the read of many books at once, which `progress` runs with its own under one lock of the
//! store.

use gatuno_core::{BookId, ChapterId, UserId};
use gatuno_store::Migration;
use gatuno_store::rusqlite::{self, Connection, Row};
use serde::{Deserialize, Serialize};

use super::owner::{Owner, Shelf};
use crate::domain::{
    Book, CachedChapter, CachedStanding, LanguageCount, LastChapter, ListProgress, ServerRead,
    ServerReading,
};

/// Version 8 of the crate's set: the `chaptersPerLanguage` and the `readingProgress` of the book,
/// as JSON. `NULL` is "never said".
pub(super) const MIGRATION: Migration = Migration {
    version: 8,
    sql: "ALTER TABLE content_books ADD COLUMN chapters_per_language TEXT; \
          ALTER TABLE content_books ADD COLUMN reading_progress TEXT;",
};

/// Version 9: which request brought the reading of a book (#487), and the count of requests.
pub(super) const ASKED_MIGRATION: Migration = Migration {
    version: 9,
    sql: "ALTER TABLE content_books ADD COLUMN reading_asked INTEGER; \
          CREATE TABLE content_asks (id INTEGER PRIMARY KEY CHECK (id = 0), \
          asked INTEGER NOT NULL);",
};

/// How many requests for books were made on this store. A request numbered above what this
/// answered was made after the call.
///
/// # Errors
/// The failure of the store.
pub fn list_requests(connection: &Connection) -> rusqlite::Result<u64> {
    let sql = "SELECT COALESCE(MAX(asked), 0) FROM content_asks";
    let asked: i64 = connection.query_row(sql, [], |row| row.get(0))?;
    Ok(asked.try_into().unwrap_or(0))
}

/// Numbers a request that is about to be sent.
pub(super) fn next_request(connection: &Connection) -> rusqlite::Result<u64> {
    let sql = "INSERT INTO content_asks (id, asked) VALUES (0, 1) \
               ON CONFLICT (id) DO UPDATE SET asked = asked + 1";
    connection.execute(sql, [])?;
    list_requests(connection)
}

/// A count per language, as the server writes it and as the cache keeps it.
#[derive(Serialize, Deserialize)]
pub(super) struct CountWire {
    language: String,
    count: u32,
}

/// `readingProgress`, as the server writes it and as the cache keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReadingWire {
    chapters_read: u32,
    last_chapter: Option<LastWire>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LastWire {
    #[serde(rename = "id")]
    identifier: String,
    index: f64,
    language_code: String,
}

/// The two parts of an answer. A last chapter with an id this crate cannot read is no chapter.
pub(super) fn parsed(counts: Option<Vec<CountWire>>, reading: Option<ReadingWire>) -> ListProgress {
    let language_count = |wire: CountWire| LanguageCount {
        language: wire.language,
        count: wire.count,
    };
    let last = |wire: LastWire| {
        Some(LastChapter {
            chapter_id: ChapterId::new(&wire.identifier).ok()?,
            index: wire.index,
            language_code: wire.language_code,
        })
    };
    ListProgress {
        chapters_per_language: counts.map(|each| each.into_iter().map(language_count).collect()),
        reading: reading.map(|wire| ServerReading {
            chapters_read: wire.chapters_read,
            last_chapter: wire.last_chapter.and_then(last),
        }),
    }
}

/// The text of the two columns; `None` for a part the answer did not have.
fn columns(list: &ListProgress) -> (Option<String>, Option<String>) {
    let counts = list.chapters_per_language.as_ref().and_then(|each| {
        let wire = |each: &LanguageCount| CountWire {
            language: each.language.clone(),
            count: each.count,
        };
        serde_json::to_string(&each.iter().map(wire).collect::<Vec<_>>()).ok()
    });
    let reading = list.reading.as_ref().and_then(|reading| {
        let wire_of = |chapter: &LastChapter| LastWire {
            identifier: chapter.chapter_id.as_str().to_owned(),
            index: chapter.index,
            language_code: chapter.language_code.clone(),
        };
        serde_json::to_string(&ReadingWire {
            chapters_read: reading.chapters_read,
            last_chapter: reading.last_chapter.as_ref().map(wire_of),
        })
        .ok()
    });
    (counts, reading)
}

/// The list progress of the two columns of a row. Text this build cannot read says nothing.
fn of_columns(counts: Option<&str>, reading: Option<&str>) -> ListProgress {
    parsed(
        counts.and_then(|text| serde_json::from_str(text).ok()),
        reading.and_then(|text| serde_json::from_str(text).ok()),
    )
}

/// Stores what an answer said of reading `book`, in its row. A part the answer did not have
/// keeps what the row has.
pub(super) fn keep_list_progress(
    shelf: Shelf<'_>,
    (book, asked): (&Book, u64),
) -> rusqlite::Result<()> {
    let (counts, reading) = columns(&book.list_progress);
    let sql = "UPDATE content_books SET \
               chapters_per_language = COALESCE(?3, chapters_per_language), \
               reading_progress = COALESCE(?4, reading_progress), \
               reading_asked = CASE WHEN ?4 IS NULL THEN reading_asked ELSE ?5 END \
               WHERE owner = ?1 AND id = ?2";
    let asked = i64::try_from(asked).unwrap_or(i64::MAX);
    let values = (shelf.owner, book.book_id.as_str(), counts, reading, asked);
    shelf.connection.execute(sql, values).map(drop)
}

/// What the row of a book says of reading it.
pub(super) fn of_row(row: &Row<'_>) -> rusqlite::Result<ListProgress> {
    let counts: Option<String> = row.get("chapters_per_language")?;
    let reading: Option<String> = row.get("reading_progress")?;
    Ok(of_columns(counts.as_deref(), reading.as_deref()))
}

/// The rows of some books of one owner.
struct Asked<'data> {
    connection: &'data Connection,
    owner: Owner,
    books: &'data [BookId],
}

impl Asked<'_> {
    /// The rows `sql` finds over the owner and then the books, which take the place of
    /// `{books}`.
    fn rows_of<T>(
        &self,
        sql: &str,
        read: fn(&Row<'_>) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<Vec<T>> {
        let marks = vec!["?"; self.books.len()].join(", ");
        let mut statement = self.connection.prepare(&sql.replace("{books}", &marks))?;
        let ids = self.books.iter().map(BookId::as_str);
        let values = std::iter::once(self.owner.as_text()).chain(ids);
        let rows = statement.query_map(rusqlite::params_from_iter(values), read)?;
        rows.collect()
    }

    fn standings(&self) -> rusqlite::Result<Vec<CachedStanding>> {
        let found = self.rows_of(
            "SELECT id, total_chapters, chapters_per_language, reading_progress, reading_asked \
             FROM content_books WHERE owner = ? AND id IN ({books})",
            book_row,
        )?;
        Ok(found.into_iter().flatten().collect())
    }

    /// Puts each chapter in the standing of its book.
    fn add_chapters(&self, standings: &mut [CachedStanding]) -> rusqlite::Result<()> {
        let found = self.rows_of(
            "SELECT id, chapter_index, language_code, server_read, book_id \
             FROM content_chapters WHERE owner = ? AND book_id IN ({books})",
            |row| Ok((row.get::<_, String>(4)?, chapter_row(row)?)),
        )?;
        add(standings, found);
        Ok(())
    }
}

fn add(standings: &mut [CachedStanding], found: Vec<(String, Option<CachedChapter>)>) {
    let read = found
        .into_iter()
        .filter_map(|(book, chapter)| Some((book, chapter?)));
    for (book, chapter) in read {
        let of_book = standings
            .iter_mut()
            .filter(|each| each.book_id.as_str() == book);
        of_book.for_each(|each| each.chapters.push(chapter.clone()));
    }
}

/// What the cache holds of `books` for `user` (`None` is the guest): one entry for each book
/// that has a row, with two queries however many books are asked.
///
/// The caller holds the lock of the store, so that what it reads of its own tables is of the
/// same moment.
///
/// # Errors
/// The failure of the store.
pub fn standings(
    connection: &Connection,
    user: Option<&UserId>,
    books: &[BookId],
) -> rusqlite::Result<Vec<CachedStanding>> {
    if books.is_empty() {
        return Ok(Vec::new());
    }
    let asked = Asked {
        connection,
        owner: Owner::of(user),
        books,
    };
    let mut standings = asked.standings()?;
    asked.add_chapters(&mut standings)?;
    Ok(standings)
}

/// `None` for a row whose id is not one this crate writes.
fn book_row(row: &Row<'_>) -> rusqlite::Result<Option<CachedStanding>> {
    let text: String = row.get(0)?;
    let total_chapters = row.get(1)?;
    let counts: Option<String> = row.get(2)?;
    let reading: Option<String> = row.get(3)?;
    let asked: Option<i64> = row.get(4)?;
    Ok(BookId::new(&text).ok().map(|book_id| CachedStanding {
        book_id,
        total_chapters,
        list: of_columns(counts.as_deref(), reading.as_deref()),
        reading_asked: asked.and_then(|asked| asked.try_into().ok()),
        chapters: Vec::new(),
    }))
}

fn chapter_row(row: &Row<'_>) -> rusqlite::Result<Option<CachedChapter>> {
    let text: String = row.get(0)?;
    let index = row.get(1)?;
    let language_code = row.get(2)?;
    let read = row.get(3)?;
    Ok(ChapterId::new(&text).ok().map(|chapter_id| CachedChapter {
        chapter_id,
        index,
        language_code,
        server_read: ServerRead::of(read),
    }))
}
