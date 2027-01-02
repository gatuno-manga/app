//! The JSON of the book endpoints, read from `gatuno-manga/api` at
//! `75a47a8f4cd6c3496af4e5d29e9e888beb5a50ea` (v2.7.0):
//!
//! - `GET /books` answers `PageDto` (`common/pagination/page.dto.ts`):
//!   `{"data": [book], "metadata": {"total", "page", "lastPage"}}`. `DataEnvelopeInterceptor`
//!   leaves a body with `data` and `metadata` as it is. The list carries no `limit`: the page
//!   size is the one asked for.
//! - `GET /books/:id` answers the bare book, with no envelope.
//! - A book is the `Book` entity (`books/domain/entities/book.ts`) without `covers`, with
//!   `cover` (a URL) and `coverMetadata` (`ImageMetadata`). `BookQueryService.toListItems` and
//!   `loadListRelations` give a list item its `authors`, `tags` and `sensitiveContent` too, and
//!   `coverVariants`, which a details answer does not have.
//!
//! - `chaptersPerLanguage` (`[{language, count}]` or `null`) is on a list item and on the details.
//!   `readingProgress` (`{chaptersRead, lastChapter: {id, title, index, languageCode} | null}`)
//!   is added to a list item for a signed-in user only (`BookListProgressInterceptor`, on
//!   `GET /books` alone, with a search or ids too); the details never have it.
//!
//! A relation the body leaves out is unknown, not empty: the cache keeps what it has.

use gatuno_core::BookId;
use serde::{Deserialize, Serialize};

use super::body::value_in;
use super::renditions::{Answered, Rendition, chosen};
use super::standing::{CountWire, ReadingWire, parsed};
use crate::domain::{
    Book, BookPage, BookType, CoverMetadata, ListQuery, Named, Relations, Timestamp,
};

#[derive(Deserialize)]
struct Listing {
    data: Vec<BookWire>,
    metadata: Option<Meta>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    total: Option<u32>,
    last_page: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookWire {
    #[serde(rename = "id")]
    identifier: String,
    title: String,
    description: Option<String>,
    cover: Option<String>,
    cover_metadata: Option<CoverWire>,
    cover_variants: Option<Vec<Rendition>>,
    #[serde(rename = "type")]
    book_type: Option<String>,
    publication: Option<u32>,
    original_language_code: Option<String>,
    total_chapters: Option<u32>,
    created_at: Option<String>,
    updated_at: Option<String>,
    authors: Option<Vec<NamedWire>>,
    tags: Option<Vec<NamedWire>>,
    sensitive_content: Option<Vec<SensitiveWire>>,
    chapters_per_language: Option<Vec<CountWire>>,
    reading_progress: Option<ReadingWire>,
}

#[derive(Deserialize)]
struct NamedWire {
    #[serde(rename = "id")]
    identifier: String,
    name: String,
}

#[derive(Deserialize)]
struct SensitiveWire {
    name: Option<String>,
}

/// The cover metadata, as the server writes it and as the cache keeps it.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CoverWire {
    width: u32,
    height: u32,
    size_bytes: Option<u64>,
    mime_type: Option<String>,
    blur_hash: Option<String>,
    dominant_color: Option<String>,
    p_hash: Option<String>,
    entropy: Option<f64>,
    format_origin: Option<String>,
}

impl CoverWire {
    /// The width in pixels of the file it describes.
    pub(super) const fn width(&self) -> u32 {
        self.width
    }
}

impl From<CoverWire> for CoverMetadata {
    fn from(wire: CoverWire) -> Self {
        Self {
            width: wire.width,
            height: wire.height,
            size_bytes: wire.size_bytes,
            mime_type: wire.mime_type,
            blur_hash: wire.blur_hash,
            dominant_color: wire.dominant_color,
            p_hash: wire.p_hash,
            entropy: wire.entropy,
            format_origin: wire.format_origin,
        }
    }
}

impl From<&CoverMetadata> for CoverWire {
    fn from(cover: &CoverMetadata) -> Self {
        Self {
            width: cover.width,
            height: cover.height,
            size_bytes: cover.size_bytes,
            mime_type: cover.mime_type.clone(),
            blur_hash: cover.blur_hash.clone(),
            dominant_color: cover.dominant_color.clone(),
            p_hash: cover.p_hash.clone(),
            entropy: cover.entropy,
            format_origin: cover.format_origin.clone(),
        }
    }
}

/// The book of a details answer. `None` when the body is not one.
pub(super) fn details(body: &[u8]) -> Option<Book> {
    book(value_in(body)?)
}

/// The page of a list answer to `query`. `None` when the body is not one.
pub(super) fn page(body: &[u8], query: &ListQuery) -> Option<BookPage> {
    let parsed: Listing = serde_json::from_slice(body).ok()?;
    let books = all(parsed.data)?;
    let counted = u32::try_from(books.len()).unwrap_or(u32::MAX);
    let meta = parsed.metadata;
    let total = meta
        .as_ref()
        .and_then(|found| found.total)
        .unwrap_or(counted);
    let last = meta.and_then(|found| found.last_page);
    Some(BookPage {
        books,
        hidden: 0,
        total,
        page: query.page,
        limit: query.effective_limit(),
        total_pages: last.unwrap_or_else(|| total.div_ceil(query.effective_limit())),
    })
}

/// The books of a list answer, whatever page it is. `None` when the body is not one.
pub(super) fn listed(body: &[u8]) -> Option<Vec<Book>> {
    let parsed: Listing = serde_json::from_slice(body).ok()?;
    all(parsed.data)
}

fn all(data: Vec<BookWire>) -> Option<Vec<Book>> {
    data.into_iter().map(book).collect()
}

fn book(wire: BookWire) -> Option<Book> {
    let relations = relations(&wire);
    let (cover, cover_metadata) = chosen(Answered {
        cover: wire.cover,
        metadata: wire.cover_metadata,
        renditions: wire.cover_variants.unwrap_or_default(),
    });
    Some(Book {
        book_id: BookId::new(&wire.identifier).ok()?,
        title: wire.title,
        description: wire.description,
        cover,
        cover_metadata,
        book_type: wire.book_type.as_deref().map(BookType::from_name),
        publication: wire.publication,
        original_language: wire
            .original_language_code
            .filter(|code| !code.trim().is_empty()),
        total_chapters: wire.total_chapters,
        created_at: wire.created_at.map(Timestamp::new),
        updated_at: wire.updated_at.map(Timestamp::new),
        relations,
        list_progress: parsed(wire.chapters_per_language, wire.reading_progress),
    })
}

/// The relations, when the body has all three.
fn relations(wire: &BookWire) -> Option<Relations> {
    let (authors, tags) = (wire.authors.as_ref()?, wire.tags.as_ref()?);
    let sensitive = wire.sensitive_content.as_ref()?;
    Some(Relations {
        authors: authors.iter().map(named).collect(),
        tags: tags.iter().map(named).collect(),
        // A class with no name is still a class: left out, it would make the book a safe one.
        sensitive_content: sensitive
            .iter()
            .map(|each| each.name.clone().unwrap_or_default())
            .collect(),
    })
}

fn named(wire: &NamedWire) -> Named {
    Named {
        identifier: wire.identifier.clone(),
        name: wire.name.clone(),
    }
}

/// The text the cache keeps of the cover metadata.
pub(super) fn cover_text(cover: &CoverMetadata) -> Option<String> {
    serde_json::to_string(&CoverWire::from(cover)).ok()
}

/// The cover metadata of cached text. `None` when the text is not what [`cover_text`] writes.
pub(super) fn cover_of(text: &str) -> Option<CoverMetadata> {
    serde_json::from_str::<CoverWire>(text)
        .ok()
        .map(CoverMetadata::from)
}
