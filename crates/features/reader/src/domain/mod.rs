//! Domain layer of the reader feature: entities, value objects and ports.
//!
//! The document model of a text chapter (#477), the limits that bound it and the builder that
//! enforces them. Nothing here reads a format: the adapters turn HTML, Markdown and plain text
//! into [`Event`]s, and the [`Builder`] makes the one model out of them.

mod body;
mod builder;
mod link;
mod model;
mod offline;
mod ports;
mod position;
mod progress;
mod session;

pub use gatuno_core::LinkTarget;

pub use crate::domain::body::{Body, DocumentError, TextBody};
pub use crate::domain::builder::{Builder, Event, Kind, Opening};
pub use crate::domain::link::{image_source, link_target};
pub use crate::domain::model::{
    Block, CodeLanguage, Document, ImageSource, InvalidReference, ListKind, ListStart, MAX_DEPTH,
    MAX_INPUT_BYTES, MAX_LANGUAGE_BYTES, MAX_LIST_START, ParseError, Span, TextFormat,
};
pub use crate::domain::offline::{Held, Links, Neighbour, Neighbours, Offline, Reach};
pub use crate::domain::ports::{
    ChapterManifests, DocumentFailure, DocumentFiles, DocumentRequest, DownloadedChapter,
    DownloadedChapters, ImageAddresses, MAX_DOCUMENT_BYTES, Pace, PageFailure, PageFiles,
    PageRequest, PortFuture, ServerReach, TextParsing, Watcher, Watching,
};
pub use crate::domain::position::{
    Fit, Place, Seen, TextPosition, TextReach, WORDS_PER_PAGE, count_words,
};
pub use crate::domain::progress::{
    Attending, FOLLOW_WINDOW, Following, News, Opened, ProgressLog, ProgressWriter, Reached,
    ReadState, ReportFailure,
};
pub use crate::domain::session::{
    ChapterName, ContentType, Loaded, Names, NotReady, PageError, PageInfo, ScanGroup, Source,
    StartAt, State,
};
