//! A page of books, and where an answer came from.

use crate::domain::book::Book;

/// Where an answer came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// The server answered just now.
    Server,
    /// The cache, because the server did not answer or is known to be away.
    Cache,
    /// The cache, because the server is there and said "too many requests" (#973). What is shown
    /// is saved data, and not offline data.
    Limited,
}

/// A value and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded<T> {
    /// The value.
    pub value: T,
    /// Where it came from.
    pub origin: Origin,
}

/// One page of the book list.
#[derive(Debug, Clone, PartialEq)]
pub struct BookPage {
    /// The books of the page. While sensitive content is hidden, the safe ones only.
    pub books: Vec<Book>,
    /// How many books of the answer the sensitive-content rule took out of `books` (`BOOK-C9`).
    /// A page is past the end of the list when it has no book and none was taken out, so a page
    /// the rule emptied is not the last one.
    pub hidden: u32,
    /// How many books match: the server's count, or the local one from the cache. The server
    /// ignores the sensitive-content filter in a search (gatuno-manga/api#138), so there it
    /// counts the hidden ones too.
    pub total: u32,
    /// The page number, from 1.
    pub page: u32,
    /// The page size that was asked for.
    pub limit: u32,
    /// The number of the last page.
    pub total_pages: u32,
}
