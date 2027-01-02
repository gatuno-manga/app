//! What the server says of how far the user is in a book, and what `progress` needs of the
//! cached rows to say it (#952).

use gatuno_core::{BookId, ChapterId};

use crate::domain::chapter::ServerRead;

/// How many chapters a book has in one language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguageCount {
    /// The language, as the server names it.
    pub language: String,
    /// The number of chapters in it.
    pub count: u32,
}

/// The chapter whose progress the server saved last.
#[derive(Debug, Clone, PartialEq)]
pub struct LastChapter {
    /// The chapter.
    pub chapter_id: ChapterId,
    /// Its number, as the server gives it: 10.5 is a chapter.
    pub index: f64,
    /// Its language.
    pub language_code: String,
}

/// The `readingProgress` of a list item, which a signed-in user gets.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerReading {
    /// The chapters marked read; one number counts once, whatever its languages.
    pub chapters_read: u32,
    /// `None` when the server has no saved progress of the book.
    pub last_chapter: Option<LastChapter>,
}

/// What an answer about a book says of reading it. A part that an answer leaves out keeps what
/// the row of the book has.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListProgress {
    /// The chapters per language.
    pub chapters_per_language: Option<Vec<LanguageCount>>,
    /// The progress of the user: on a list item of a signed-in user only.
    pub reading: Option<ServerReading>,
}

/// One cached chapter of a book.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedChapter {
    /// The chapter.
    pub chapter_id: ChapterId,
    /// Its number.
    pub index: f64,
    /// Its language.
    pub language_code: String,
    /// The read mark of the server.
    pub server_read: ServerRead,
}

/// What the cache holds of one book of one user, for the position in it.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedStanding {
    /// The book.
    pub book_id: BookId,
    /// The chapters of the book, when known.
    pub total_chapters: Option<u32>,
    /// What the server said last.
    pub list: ListProgress,
    /// The number of the request that brought [`ListProgress::reading`], see
    /// `adapters::list_requests`; `None` when none said it.
    pub reading_asked: Option<u64>,
    /// The chapters this device has seen.
    pub chapters: Vec<CachedChapter>,
}
