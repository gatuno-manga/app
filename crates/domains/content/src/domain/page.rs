//! A page of books, and where an answer came from.

use crate::domain::book::Book;

/// Where an answer came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// The server answered just now.
    Server,
    /// The cache, because the server could not be reached.
    Cache,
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
    /// The books of the page.
    pub books: Vec<Book>,
    /// How many books match: the server's count, or the local one from the cache.
    pub total: u32,
    /// The page number, from 1.
    pub page: u32,
    /// The page size that was asked for.
    pub limit: u32,
    /// The number of the last page.
    pub total_pages: u32,
}
