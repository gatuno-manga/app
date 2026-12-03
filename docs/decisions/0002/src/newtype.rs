//! Candidates (a) and (b): a Rust newtype crossing as a `UniFFI` custom type.

use std::sync::Arc;

use crate::ErrorCode;

/// Entity id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NtId(pub u64);
uniffi::custom_newtype!(NtId, u64);

/// Human readable slug.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NtSlug(pub String);
uniffi::custom_newtype!(NtSlug, String);

const fn make_id(value: u64) -> NtId {
    NtId(value)
}

const fn make_slug(value: String) -> NtSlug {
    NtSlug(value)
}

/// Author nested inside a book.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct NtAuthor {
    /// Author id.
    pub identifier: NtId,
    /// Display name.
    pub name: String,
}

/// Chapter nested inside a book.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct NtChapter {
    /// Chapter id.
    pub identifier: NtId,
    /// Chapter slug.
    pub slug: NtSlug,
    /// Position in the book.
    pub number: u32,
}

/// A book with nested structs, like the real catalogue payload.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct NtBook {
    /// Book id.
    pub identifier: NtId,
    /// Book slug.
    pub slug: NtSlug,
    /// Title text.
    pub title: String,
    /// Author record.
    pub author: NtAuthor,
    /// Chapters in reading order.
    pub chapters: Vec<NtChapter>,
    /// Optional cover id.
    pub cover: Option<NtId>,
}

/// One page of books with a cursor.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct NtPage {
    /// Items on this page.
    pub items: Vec<NtBook>,
    /// Cursor of the next page.
    pub next: Option<NtId>,
    /// Total item count.
    pub total: u32,
}

/// Record with a mix of newtype fields.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct NtMixed {
    /// Own id.
    pub identifier: NtId,
    /// Own slug.
    pub slug: NtSlug,
    /// Parent id.
    pub parent: Option<NtId>,
}

/// Receiver of pushed ids (the event path).
#[uniffi::export(with_foreign)]
pub trait NtListener: Send + Sync {
    /// Called once per pushed id.
    fn on_identifier(&self, identifier: NtId);
}

/// Returns the id unchanged.
#[uniffi::export]
#[must_use]
pub const fn nt_echo_id(identifier: NtId) -> NtId {
    identifier
}

/// Returns the slug unchanged.
#[uniffi::export]
#[must_use]
pub const fn nt_echo_slug(slug: NtSlug) -> NtSlug {
    slug
}

/// Returns the optional id unchanged.
#[uniffi::export]
#[must_use]
pub const fn nt_echo_opt(identifier: Option<NtId>) -> Option<NtId> {
    identifier
}

/// Returns the ids unchanged.
#[uniffi::export]
#[must_use]
pub const fn nt_echo_ids(ids: Vec<NtId>) -> Vec<NtId> {
    ids
}

/// Returns the record unchanged.
#[uniffi::export]
#[must_use]
pub const fn nt_echo_mixed(mixed: NtMixed) -> NtMixed {
    mixed
}

/// Builds `count` ids.
#[uniffi::export]
#[must_use]
pub fn nt_ids(count: u32) -> Vec<NtId> {
    (0..count).map(|index| make_id(u64::from(index))).collect()
}

fn book(index: u32, chapters: u32) -> NtBook {
    let base = u64::from(index);
    NtBook {
        identifier: make_id(base),
        slug: make_slug(format!("book-{index}")),
        title: format!("Book number {index}"),
        author: NtAuthor {
            identifier: make_id(base.saturating_add(1_000_000)),
            name: format!("Author {index}"),
        },
        chapters: (0..chapters)
            .map(|number| NtChapter {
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
pub fn nt_books(count: u32, chapters: u32) -> Vec<NtBook> {
    (0..count).map(|index| book(index, chapters)).collect()
}

/// Builds one page of `count` books of `chapters` chapters each.
#[uniffi::export]
#[must_use]
pub fn nt_page(count: u32, chapters: u32) -> NtPage {
    NtPage {
        items: nt_books(count, chapters),
        next: Some(make_id(u64::from(count))),
        total: count,
    }
}

/// Fails with `ErrorCode::NotFound` for id 0 and echoes any other id.
///
/// # Errors
/// Returns `ErrorCode::NotFound` for id 0.
#[uniffi::export]
pub fn nt_lookup(identifier: NtId) -> Result<NtId, ErrorCode> {
    if identifier == make_id(0) {
        Err(ErrorCode::NotFound)
    } else {
        Ok(identifier)
    }
}

/// Pushes `count` ids to the listener.
#[uniffi::export]
pub fn nt_emit(listener: &Arc<dyn NtListener>, count: u32) {
    for index in 0..count {
        listener.on_identifier(make_id(u64::from(index)));
    }
}
