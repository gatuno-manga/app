//! The domain of the content crate: books, the list query, the typed failures and the ports.
//! It imports `gatuno-core`, std and `thiserror` only.

mod book;
mod chapter;
mod chapter_port;
mod covers;
mod error;
mod labels;
mod page;
mod ports;
mod query;
mod scan_group;
mod standing;

pub use crate::domain::book::{
    Book, BookFace, BookType, CoverMetadata, Named, Relations, Timestamp,
};
pub use crate::domain::chapter::{
    CHAPTER_PAGE_LIMIT, Chapter, ChapterContent, ChapterKind, ChapterPage, ChapterQuery,
    DocumentFormat, ImageMetadata, Manifest, Neighbours, PageImage, ScrapingStatus, ServerRead,
    TextFormat, Unfinished,
};
pub use crate::domain::chapter_port::ChapterRepository;
pub use crate::domain::covers::{BOOK_RETENTION, COVER_WIDTH, CoverKeeper};
pub use crate::domain::error::{CacheError, ContentError, ManifestFailure};
pub use crate::domain::labels::LabelRepository;
pub use crate::domain::page::{BookPage, Loaded, Origin};
pub use crate::domain::ports::{BookRepository, PortFuture};
pub use crate::domain::query::{
    IdFilter, ListQuery, Logic, Order, OrderBy, Publication, PublicationOperator,
};
pub use crate::domain::scan_group::{SCAN_GROUP_NAME_LIMIT, ScanGroup};
pub use crate::domain::standing::{
    CachedChapter, CachedStanding, LanguageCount, LastChapter, ListProgress, ServerReading,
};
