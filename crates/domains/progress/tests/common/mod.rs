//! What the tests of the crate share: the progress object over the in-memory store.

use std::sync::Arc;

use gatuno_content::ChapterKind;
use gatuno_core::{BookId, ChapterId, UserId};
use gatuno_progress::{ChapterRef, Progress, Save, Target, UserKey};
use gatuno_store::Migrations;
use gatuno_testkit::in_memory_store;

/// A first user.
pub const ADA: &str = "123e4567-e89b-12d3-a456-4266141740a1";
/// A second user.
pub const BOB: &str = "123e4567-e89b-12d3-a456-4266141740b2";

/// The id of a book of the fixtures, from its number.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn book(number: u32) -> BookId {
    BookId::new(&format!("123e4567-e89b-12d3-a456-4266141741{number:02}")).expect("id")
}

/// The id of a chapter of the fixtures, from its number.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("123e4567-e89b-12d3-a456-4266141742{number:02}")).expect("id")
}

/// The key of a signed-in user.
///
/// # Panics
/// Never: the ids are constants.
#[must_use]
pub fn user(text: &str) -> UserKey {
    UserKey::User(UserId::new(text).expect("id"))
}

/// The progress object over a fresh in-memory store.
///
/// # Panics
/// Never: the store opens in memory.
#[must_use]
pub fn progress() -> Progress {
    let database = in_memory_store(&[Progress::set()]).expect("store");
    Progress::build(Arc::new(database))
}

/// What a save of the fixtures is made of.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// The number of the book.
    pub book: u32,
    /// The number of the chapter.
    pub chapter: u32,
    /// How the chapter is delivered.
    pub kind: ChapterKind,
    /// The number of pages, when known.
    pub total_pages: Option<u32>,
    /// The page index reached.
    pub page: u32,
}

/// A save of an image chapter of book 1: the chapter number, the pages and the page reached.
#[must_use]
pub fn image(user: &UserKey, (chapter_number, pages, page): (u32, u32, u32)) -> Save {
    let spec = Spec {
        book: 1,
        chapter: chapter_number,
        kind: ChapterKind::Image,
        total_pages: Some(pages),
        page,
    };
    save(user, spec)
}

/// A save of any chapter.
#[must_use]
pub fn save(user: &UserKey, spec: Spec) -> Save {
    Save {
        user: user.clone(),
        target: Target {
            book: book(spec.book),
            chapter: chapter(spec.chapter),
            kind: spec.kind,
            total_pages: spec.total_pages,
        },
        page: spec.page,
    }
}

/// A chapter of the fixtures with its book.
#[must_use]
pub fn chapter_ref(book_number: u32, chapter_number: u32) -> ChapterRef {
    ChapterRef {
        book: book(book_number),
        chapter: chapter(chapter_number),
    }
}

/// A save of the first page of a five-page image chapter, for the book and chapter numbers.
#[must_use]
pub fn opened(user: &UserKey, book_number: u32, chapter_number: u32) -> Save {
    let spec = Spec {
        book: book_number,
        chapter: chapter_number,
        kind: ChapterKind::Image,
        total_pages: Some(5),
        page: 0,
    };
    save(user, spec)
}
