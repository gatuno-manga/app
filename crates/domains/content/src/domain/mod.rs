//! The domain of the content crate: books, the list query, the typed failures and the ports.
//! It imports `gatuno-core`, std and `thiserror` only.

mod book;
mod covers;
mod error;
mod page;
mod ports;
mod query;

pub use crate::domain::book::{Book, BookType, CoverMetadata, Named, Relations, Timestamp};
pub use crate::domain::covers::{BOOK_RETENTION, CoverKeeper};
pub use crate::domain::error::{CacheError, ContentError};
pub use crate::domain::page::{BookPage, Loaded, Origin};
pub use crate::domain::ports::{BookRepository, PortFuture};
pub use crate::domain::query::{
    IdFilter, ListQuery, Logic, Order, OrderBy, Publication, PublicationOperator,
};
