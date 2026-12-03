//! Candidate (d): raw primitives across the boundary, newtypes stay inside Rust.

use std::sync::Arc;

use crate::ErrorCode;

const fn make_id(value: u64) -> u64 {
    value
}

const fn make_slug(value: String) -> String {
    value
}

/// Author nested inside a book.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RawAuthor {
    /// Author id.
    pub identifier: u64,
    /// Display name.
    pub name: String,
}

/// Chapter nested inside a book.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RawChapter {
    /// Chapter id.
    pub identifier: u64,
    /// Chapter slug.
    pub slug: String,
    /// Position in the book.
    pub number: u32,
}

/// A book with nested structs, like the real catalogue payload.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RawBook {
    /// Book id.
    pub identifier: u64,
    /// Book slug.
    pub slug: String,
    /// Title text.
    pub title: String,
    /// Author record.
    pub author: RawAuthor,
    /// Chapters in reading order.
    pub chapters: Vec<RawChapter>,
    /// Optional cover id.
    pub cover: Option<u64>,
}

/// One page of books with a cursor.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RawPage {
    /// Items on this page.
    pub items: Vec<RawBook>,
    /// Cursor of the next page.
    pub next: Option<u64>,
    /// Total item count.
    pub total: u32,
}

/// Record with a mix of newtype fields.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RawMixed {
    /// Own id.
    pub identifier: u64,
    /// Own slug.
    pub slug: String,
    /// Parent id.
    pub parent: Option<u64>,
}

/// Receiver of pushed ids (the event path).
#[uniffi::export(with_foreign)]
pub trait RawListener: Send + Sync {
    /// Called once per pushed id.
    fn on_identifier(&self, identifier: u64);
}

/// Returns the id unchanged.
#[uniffi::export]
#[must_use]
pub const fn raw_echo_id(identifier: u64) -> u64 {
    identifier
}

/// Returns the slug unchanged.
#[uniffi::export]
#[must_use]
pub const fn raw_echo_slug(slug: String) -> String {
    slug
}

/// Returns the optional id unchanged.
#[uniffi::export]
#[must_use]
pub const fn raw_echo_opt(identifier: Option<u64>) -> Option<u64> {
    identifier
}

/// Returns the ids unchanged.
#[uniffi::export]
#[must_use]
pub const fn raw_echo_ids(ids: Vec<u64>) -> Vec<u64> {
    ids
}

/// Returns the record unchanged.
#[uniffi::export]
#[must_use]
pub const fn raw_echo_mixed(mixed: RawMixed) -> RawMixed {
    mixed
}

/// Builds `count` ids.
#[uniffi::export]
#[must_use]
pub fn raw_ids(count: u32) -> Vec<u64> {
    (0..count).map(|index| make_id(u64::from(index))).collect()
}

fn book(index: u32, chapters: u32) -> RawBook {
    let base = u64::from(index);
    RawBook {
        identifier: make_id(base),
        slug: make_slug(format!("book-{index}")),
        title: format!("Book number {index}"),
        author: RawAuthor {
            identifier: make_id(base.saturating_add(1_000_000)),
            name: format!("Author {index}"),
        },
        chapters: (0..chapters)
            .map(|number| RawChapter {
                identifier: make_id(base.saturating_mul(1000).saturating_add(u64::from(number))),
                slug: make_slug(format!("chapter-{number}")),
                number,
            })
            .collect(),
        cover: Some(make_id(base.saturating_add(2_000_000))),
    }
}

/// Builds `count` books of `chapters` chapters each.
#[uniffi::export]
#[must_use]
pub fn raw_books(count: u32, chapters: u32) -> Vec<RawBook> {
    (0..count).map(|index| book(index, chapters)).collect()
}

/// Builds one page of `count` books of `chapters` chapters each.
#[uniffi::export]
#[must_use]
pub fn raw_page(count: u32, chapters: u32) -> RawPage {
    RawPage {
        items: raw_books(count, chapters),
        next: Some(make_id(u64::from(count))),
        total: count,
    }
}

/// Fails with `ErrorCode::NotFound` for id 0 and echoes any other id.
///
/// # Errors
/// Returns `ErrorCode::NotFound` for id 0.
#[uniffi::export]
pub const fn raw_lookup(identifier: u64) -> Result<u64, ErrorCode> {
    if identifier == make_id(0) {
        Err(ErrorCode::NotFound)
    } else {
        Ok(identifier)
    }
}

/// Pushes `count` ids to the listener.
#[uniffi::export]
pub fn raw_emit(listener: &Arc<dyn RawListener>, count: u32) {
    for index in 0..count {
        listener.on_identifier(make_id(u64::from(index)));
    }
}
