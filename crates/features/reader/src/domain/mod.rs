//! Domain layer of the reader feature: entities, value objects and ports.
//!
//! The document model of a text chapter (#477), the limits that bound it and the builder that
//! enforces them. Nothing here reads a format: the adapters turn HTML, Markdown and plain text
//! into [`Event`]s, and the [`Builder`] makes the one model out of them.

mod body;
mod builder;
mod link;
mod model;
mod ports;
mod session;

pub use crate::domain::body::{Body, DocumentError, TextBody};
pub use crate::domain::builder::{Builder, Event, Kind, Opening};
pub use crate::domain::link::{image_source, link_target};
pub use crate::domain::model::{
    Block, Document, ImageSource, InvalidReference, LinkTarget, ListKind, MAX_DEPTH,
    MAX_INPUT_BYTES, ParseError, Span, TextFormat,
};
pub use crate::domain::ports::{
    ChapterManifests, DocumentFailure, DocumentFiles, DocumentRequest, DownloadedChapter,
    DownloadedChapters, MAX_DOCUMENT_BYTES, PageFailure, PageFiles, PageRequest, PortFuture,
    TextParsing,
};
pub use crate::domain::session::{
    ContentType, Failure, Loaded, NotReady, PageError, PageInfo, Source, State,
};
