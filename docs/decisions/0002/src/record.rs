//! Candidate (c): the newtype crossing as a `UniFFI` record.

use std::sync::Arc;

use crate::ErrorCode;

/// Entity id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecId {
    /// Wrapped value.
    pub value: u64,
}

/// Human readable slug.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecSlug {
    /// Wrapped value.
    pub value: String,
}

const fn make_id(value: u64) -> RecId {
    RecId { value }
}

const fn make_slug(value: String) -> RecSlug {
    RecSlug { value }
}

/// Author nested inside a book.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecAuthor {
    /// Author id.
    pub identifier: RecId,
    /// Display name.
    pub name: String,
}

/// Chapter nested inside a book.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecChapter {
    /// Chapter id.
    pub identifier: RecId,
    /// Chapter slug.
    pub slug: RecSlug,
    /// Position in the book.
    pub number: u32,
}

/// A book with nested structs, like the real catalogue payload.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecBook {
    /// Book id.
    pub identifier: RecId,
    /// Book slug.
    pub slug: RecSlug,
    /// Title text.
    pub title: String,
    /// Author record.
    pub author: RecAuthor,
    /// Chapters in reading order.
    pub chapters: Vec<RecChapter>,
    /// Optional cover id.
    pub cover: Option<RecId>,
}

/// One page of books with a cursor.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecPage {
    /// Items on this page.
    pub items: Vec<RecBook>,
    /// Cursor of the next page.
    pub next: Option<RecId>,
    /// Total item count.
    pub total: u32,
}

/// Record with a mix of newtype fields.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct RecMixed {
    /// Own id.
    pub identifier: RecId,
    /// Own slug.
    pub slug: RecSlug,
    /// Parent id.
    pub parent: Option<RecId>,
}

/// Receiver of pushed ids (the event path).
#[uniffi::export(with_foreign)]
pub trait RecListener: Send + Sync {
    /// Called once per pushed id.
    fn on_identifier(&self, identifier: RecId);
}

/// Returns the id unchanged.
#[uniffi::export]
#[must_use]
pub const fn rec_echo_id(identifier: RecId) -> RecId {
    identifier
}

/// Returns the slug unchanged.
#[uniffi::export]
#[must_use]
pub const fn rec_echo_slug(slug: RecSlug) -> RecSlug {
    slug
}

/// Returns the optional id unchanged.
#[uniffi::export]
#[must_use]
pub const fn rec_echo_opt(identifier: Option<RecId>) -> Option<RecId> {
    identifier
}

/// Returns the ids unchanged.
#[uniffi::export]
#[must_use]
pub const fn rec_echo_ids(ids: Vec<RecId>) -> Vec<RecId> {
    ids
}

/// Returns the record unchanged.
#[uniffi::export]
#[must_use]
pub const fn rec_echo_mixed(mixed: RecMixed) -> RecMixed {
    mixed
}

/// Builds `count` ids.
#[uniffi::export]
#[must_use]
pub fn rec_ids(count: u32) -> Vec<RecId> {
    (0..count).map(|index| make_id(u64::from(index))).collect()
}

fn book(index: u32, chapters: u32) -> RecBook {
    let base = u64::from(index);
    RecBook {
        identifier: make_id(base),
        slug: make_slug(format!("book-{index}")),
        title: format!("Book number {index}"),
        author: RecAuthor {
            identifier: make_id(base.saturating_add(1_000_000)),
            name: format!("Author {index}"),
        },
        chapters: (0..chapters)
            .map(|number| RecChapter {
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
pub fn rec_books(count: u32, chapters: u32) -> Vec<RecBook> {
    (0..count).map(|index| book(index, chapters)).collect()
}

/// Builds one page of `count` books of `chapters` chapters each.
#[uniffi::export]
#[must_use]
pub fn rec_page(count: u32, chapters: u32) -> RecPage {
    RecPage {
        items: rec_books(count, chapters),
        next: Some(make_id(u64::from(count))),
        total: count,
    }
}

/// Fails with `ErrorCode::NotFound` for id 0 and echoes any other id.
///
/// # Errors
/// Returns `ErrorCode::NotFound` for id 0.
#[uniffi::export]
pub fn rec_lookup(identifier: RecId) -> Result<RecId, ErrorCode> {
    if identifier == make_id(0) {
        Err(ErrorCode::NotFound)
    } else {
        Ok(identifier)
    }
}

/// Pushes `count` ids to the listener.
#[uniffi::export]
pub fn rec_emit(listener: &Arc<dyn RecListener>, count: u32) {
    for index in 0..count {
        listener.on_identifier(make_id(u64::from(index)));
    }
}
