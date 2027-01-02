//! The JSON of the chapter endpoints, read from `gatuno-manga/api` at
//! `1bddf0d48a1db8288c8bfcd128ac03ac799d8cee`:
//!
//! - `GET /books/:id/chapters` answers `BookChaptersCursorPageDto`
//!   (`book-chapters-cursor-page.dto.ts`): `{"data": [item], "nextCursor", "hasNextPage",
//!   "availableLanguages"}`; `DataEnvelopeInterceptor` leaves a body with `data` and
//!   `hasNextPage` as it is. An item is `{id, title, index, languageCode, contentType,
//!   scrapingStatus, read?}`; `read` is there for a signed-in user only (`BookQueryService.getChapters`,
//!   v2.7.0), so an access token the api does not take leaves it out too.
//! - `GET /chapters/:id` answers the `Chapter` entity (`chapter.ts`) as `ChapterService.getChapter`
//!   builds it, bare: `index` as the text of a decimal (`"1.00000"`), `bookId`, `previous` and `next`
//!   (ids, left out when there is none), and by `contentType` the `pages` (image: `{index, path,
//!   metadata}` with `path` a full URL and `metadata` an `ImageMetadata` with `sizeBytes`),
//!   `documentPath` and `documentFormat` (document), or `content` and `contentFormat` (text).
//!   The api gives no size for a document file. Since v2.7.0 it has the `scanGroups`
//!   (`scan_groups.rs`), which a list item has not.
//!
//! Since v2.6.0 a repeated scrape sets `scrapingStatus` to `process`, and to `error` when it
//! fails, and the chapter keeps its content until the new one replaces it
//! (`ChapterService.resetChapter`, `ChapterScrapingSharedService.failChapterScraping`). The
//! chapter itself is answered with that content; a list item has none to tell by.

use gatuno_core::{BookId, ChapterId};
use serde::Deserialize;
use serde_json::Value;

use super::body::{decimal, value_in};
use super::scan_groups::groups_in;
use super::wire::CoverWire;
use crate::domain::{
    Chapter, ChapterContent, ChapterKind, ChapterPage, DocumentFormat, Manifest, Neighbours,
    PageImage, ScrapingStatus, ServerRead, TextFormat, Unfinished,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    data: Vec<ItemWire>,
    next_cursor: Option<String>,
    has_next_page: Option<bool>,
    available_languages: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItemWire {
    #[serde(rename = "id")]
    identifier: String,
    title: Option<String>,
    index: f64,
    language_code: String,
    content_type: String,
    scraping_status: Option<String>,
    read: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChapterWire {
    #[serde(rename = "id")]
    identifier: String,
    book_id: String,
    title: Option<String>,
    #[serde(deserialize_with = "decimal")]
    index: f64,
    language_code: String,
    content_type: String,
    content: Option<String>,
    content_format: Option<String>,
    document_path: Option<String>,
    document_format: Option<String>,
    scraping_status: Option<String>,
    pages: Option<Vec<PageWire>>,
    previous: Option<String>,
    next: Option<String>,
    #[serde(default)]
    scan_groups: Value,
}

#[derive(Deserialize)]
struct PageWire {
    index: u32,
    path: String,
    metadata: Option<CoverWire>,
}

/// The page of a chapter list answer for `book`. `None` when the body is not one.
pub(super) fn page(body: &[u8], book: &BookId) -> Option<ChapterPage> {
    let parsed: Listing = serde_json::from_slice(body).ok()?;
    let chapters = readable(parsed.data, book);
    let has_next_page = parsed.has_next_page.unwrap_or(false);
    Some(ChapterPage {
        chapters,
        next_cursor: parsed.next_cursor.filter(|_| has_next_page),
        available_languages: parsed.available_languages.unwrap_or_default(),
    })
}

/// The items this crate can read. One it cannot (an id, a `contentType` or a `scrapingStatus` it
/// does not know) is left out and logged rather than failing the page: the others can still be
/// opened.
fn readable(items: Vec<ItemWire>, book: &BookId) -> Vec<Chapter> {
    let listed = items.len();
    let chapters: Vec<_> = items
        .into_iter()
        .filter_map(|item| item_chapter(item, book))
        .collect();
    let skipped = listed.saturating_sub(chapters.len());
    if skipped > 0 {
        note_skipped(skipped);
    }
    chapters
}

fn note_skipped(skipped: usize) {
    tracing::warn!(skipped, "chapters of the list skipped: a value is unknown");
}

fn item_chapter(item: ItemWire, book: &BookId) -> Option<Chapter> {
    Some(Chapter {
        chapter_id: ChapterId::new(&item.identifier).ok()?,
        book_id: book.clone(),
        title: item.title,
        index: item.index,
        language_code: item.language_code,
        kind: ChapterKind::from_name(&item.content_type)?,
        status: status_of(item.scraping_status.as_deref()).ok()?,
        neighbours: None,
        server_read: ServerRead::of(item.read),
    })
}

/// The status of an optional name, which is `Ok(None)` for no name. `Err` for a name that is
/// not a status.
fn status_of(name: Option<&str>) -> Result<Option<ScrapingStatus>, Unknown> {
    name.map(|text| ScrapingStatus::from_name(text).ok_or(Unknown))
        .transpose()
}

/// A name or an id the server sent that this crate does not know.
struct Unknown;

/// The manifest of a chapter answer. `None` when the body is not one, or a ready chapter lacks
/// what its kind needs.
pub(super) fn manifest(body: &[u8]) -> Option<Manifest> {
    let wire: ChapterWire = value_in(body)?;
    let kind = ChapterKind::from_name(&wire.content_type)?;
    let status = status_of(wire.scraping_status.as_deref()).ok()?;
    let chapter = chapter_of(&wire, kind, status)?;
    let scan_groups = groups_in(&wire.scan_groups);
    let content = content_of(wire, kind);
    let (chapter, content) = match unfinished_of(status) {
        Some(state) => scraped_again(chapter, content, state),
        None => (chapter, content?),
    };
    Some(Manifest {
        chapter,
        content,
        scan_groups,
    })
}

/// The chapters of the answer to `POST /chapters/batch/data`: a bare list of the `Chapter`
/// entity with its `bookId` (`ChapterService.mapChaptersForSync`, v2.7.0). One that cannot be
/// read is left out and logged. `None` when the body is not a list.
pub(super) fn batch(body: &[u8]) -> Option<Vec<Chapter>> {
    let items: Vec<Value> = value_in(body)?;
    let listed = items.len();
    let chapters: Vec<_> = items.into_iter().filter_map(batch_chapter).collect();
    let skipped = listed.saturating_sub(chapters.len());
    if skipped > 0 {
        note_skipped(skipped);
    }
    Some(chapters)
}

fn batch_chapter(item: Value) -> Option<Chapter> {
    let wire: ChapterWire = serde_json::from_value(item).ok()?;
    let kind = ChapterKind::from_name(&wire.content_type)?;
    let status = status_of(wire.scraping_status.as_deref()).ok()?;
    chapter_of(&wire, kind, status)
}

/// The chapter of an answer, with its neighbours. `None` when an id is not one.
fn chapter_of(
    wire: &ChapterWire,
    kind: ChapterKind,
    status: Option<ScrapingStatus>,
) -> Option<Chapter> {
    let neighbours = Neighbours {
        previous: optional_id(wire.previous.as_deref()).ok()?,
        next: optional_id(wire.next.as_deref()).ok()?,
    };
    Some(Chapter {
        chapter_id: ChapterId::new(&wire.identifier).ok()?,
        book_id: BookId::new(&wire.book_id).ok()?,
        title: wire.title.clone(),
        index: wire.index,
        language_code: wire.language_code.clone(),
        kind,
        status,
        neighbours: Some(neighbours),
        server_read: ServerRead::Unknown,
    })
}

const fn unfinished_of(status: Option<ScrapingStatus>) -> Option<Unfinished> {
    match status {
        Some(ScrapingStatus::Processing) => Some(Unfinished::Processing),
        Some(ScrapingStatus::Failed) => Some(Unfinished::Failed),
        Some(ScrapingStatus::Ready) | None => None,
    }
}

/// The chapter and its content while the server scrapes it, or after that failed: ready when the
/// answer has the content, which is then what an earlier scrape left.
fn scraped_again(
    chapter: Chapter,
    content: Option<ChapterContent>,
    state: Unfinished,
) -> (Chapter, ChapterContent) {
    match content.filter(ChapterContent::has_some) {
        Some(content) => (chapter.with_content(), content),
        None => (chapter, ChapterContent::NotReady(state)),
    }
}

fn optional_id(text: Option<&str>) -> Result<Option<ChapterId>, Unknown> {
    text.map(|value| ChapterId::new(value).map_err(|_| Unknown))
        .transpose()
}

/// What the answer holds. `None` when it lacks what its kind needs.
fn content_of(wire: ChapterWire, kind: ChapterKind) -> Option<ChapterContent> {
    match kind {
        ChapterKind::Image => Some(ChapterContent::Images {
            pages: pages_of(wire.pages.unwrap_or_default()),
        }),
        ChapterKind::Document => Some(ChapterContent::Document {
            format: DocumentFormat::from_name(wire.document_format.as_deref()?)?,
            url: wire.document_path?,
            size_bytes: None,
        }),
        ChapterKind::Text => Some(ChapterContent::Text {
            format: wire
                .content_format
                .as_deref()
                .map_or(Some(TextFormat::Plain), TextFormat::from_name)?,
            content: wire.content?,
        }),
    }
}

/// The pages in reading order.
fn pages_of(mut wires: Vec<PageWire>) -> Vec<PageImage> {
    wires.sort_by_key(|page| page.index);
    wires
        .into_iter()
        .map(|page| PageImage {
            index: page.index,
            url: page.path,
            metadata: page.metadata.map(Into::into),
        })
        .collect()
}
