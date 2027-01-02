//! The reader feature crate.
//!
//! # Text chapters (#477)
//!
//! [`application::ParseText`] turns the bytes of a text chapter (HTML, Markdown or plain text)
//! into the one [`domain::Document`] the renderer draws. It is a pure function of its input.
//! The limits, as constants of [`domain`]:
//!
//! - [`domain::MAX_INPUT_BYTES`]: 2 MiB (2,097,152 bytes). An input of exactly that size
//!   parses; one byte more is [`domain::ParseError::TooLarge`], before any parsing.
//! - [`domain::MAX_DEPTH`]: 16 levels of nesting, blocks and spans together. What would open a
//!   level 17 is flattened into level 16 and keeps its text.
//! - A link keeps its target only for `http` and `https`; an image reference only for those or
//!   for a path with no scheme. Scripts, styles, event attributes and inline styles are dropped.
//!
//! # Opening a chapter (#473)
//!
//! [`Reader::open`] builds the [`Screen`] of a reader destination from a chapter id and a page.
//! The screen holds one [`application::Session`] per opened chapter: the downloaded copy through
//! `downloads` when there is a whole one (`READ-O1`), else the manifest from `content` and the
//! pages through the page cache of `images`. Its state is [`domain::State`], and a page is asked
//! for by position. Rust owns the files: the page request answers with a file of the page cache
//! or of the download, for the image pipeline, and no image bytes cross the FFI.
//!
//! # Text and document chapters (#753)
//!
//! A text chapter is parsed when it opens: [`domain::Loaded::body`] is [`domain::Body::Text`]
//! with the format and the [`domain::Document`], or the typed [`domain::ParseError`] when the
//! text is over the limit of the parser. A document chapter is [`domain::Body::Document`], and
//! its file is asked for with [`Screen::document`], the way a page is: the downloaded
//! `document.<fmt>` first, else the server, fetched with the one HTTP client into the document
//! directory of [`Wiring::documents`] (a Rust-owned one, at most four files and 128 MiB each,
//! checked against the first bytes of the format, read only while the server answers). A file
//! gone when it is answered is fetched once more, then fails (decision 47).
//!
//! # Images of a text chapter (#785)
//!
//! [`Screen::image`] gives the file of an image the text shows. The reference is resolved as a
//! URL against `<server>/chapters/<chapter id>/` ([`adapters::image_url`]), never decoded and
//! never a path, and fetched through the page cache like an online page: 20 MiB at most, an
//! image content type, nothing while the server does not answer. At most four download at once, each within a minute. A reference the open chapter does not show is refused before any request.
//!
//! # Progress (#582)
//!
//! The session reports what is read to `progress` under the scope that `progress` hands out
//! when the chapter opens: the page it opened at, when it has no row yet, and every move of the
//! reader, also back ([`Screen::page_visible`]). Reports are coalesced (the last of the pages
//! queued behind a save) and saved off the screen's path; a document chapter has no pages to
//! report yet (#759). [`Screen::mark_finished`] finishes the chapter for the way
//! to the next one. The read mark is asked for at most once per opened
//! chapter and a change of chapter resets that guard. The last reports are saved when the
//! session ends. A guest reports like a signed-in user and keeps everything on the device. The
//! page the screen resumes at is the object's own: [`Screen::current_page`].
//!
//! # The position of a text chapter (#942)
//!
//! A text chapter has pages of 300 words, counted over its raw text exactly as the website
//! counts them ([`domain::count_words`]). The screen reports the [`domain::Place`] at its top
//! and at its bottom ([`Screen::text_visible`]), and [`domain::TextPosition`] says which page
//! that is, from the words of the blocks; [`domain::TextBody::start`] is the place a chapter
//! opens at. It counts as read at 80% of the read part and as completed at its end.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_content::Content;
use gatuno_core::ChapterId;
use gatuno_downloads::Reading;
use gatuno_http::Http;
use gatuno_images::Images;
use gatuno_progress::Progress;
use tokio::runtime::Handle;

use crate::adapters::{
    ContentManifests, DiskDocuments, DiskPages, HttpReach, ParsedText, ReadingDownloads,
    ServerAddresses, StoredReports,
};
use crate::application::{Ports, Screen, Start};

/// What the reader object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The chapters and their manifests.
    pub content: Arc<Content>,
    /// The downloaded copies, read.
    pub reading: Arc<Reading>,
    /// The page cache.
    pub images: Arc<Images>,
    /// The directory of the document cache: a Rust-owned one that holds nothing else.
    pub documents: PathBuf,
    /// The reading progress: what the screens report and the page they resume at.
    pub progress: Arc<Progress>,
    /// The client, for whether the server answers.
    pub http: Arc<Http>,
    /// The runtime the loads of the screens run on.
    pub runtime: Handle,
}

/// The reader feature object, built once by `gatuno-ffi` in tier order. It builds one
/// [`Screen`] per opened reader destination.
#[derive(Debug)]
pub struct Reader {
    ports: Ports,
    runtime: Handle,
}

impl Reader {
    /// Builds the object over the downloaded copies, `content` and the page cache.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let ports = Ports {
            downloads: Arc::new(ReadingDownloads::new(wiring.reading)),
            manifests: Arc::new(ContentManifests::new(wiring.content)),
            pages: Arc::new(DiskPages::new(wiring.images)),
            images: Arc::new(ServerAddresses::new(Arc::clone(&wiring.http))),
            documents: Arc::new(DiskDocuments::new(
                Arc::clone(&wiring.http),
                wiring.documents,
            )),
            texts: Arc::new(ParsedText::new()),
            progress: Arc::new(StoredReports::new(wiring.progress)),
            server: Arc::new(HttpReach::new(wiring.http)),
        };
        Self {
            ports,
            runtime: wiring.runtime,
        }
    }

    /// The screen of the reader destination for `chapter` at `page`: a guest can open it
    /// (`READ-R1`, `READ-R2`). Without a page it opens at the page `progress` kept for the
    /// chapter, else at 0; a finished chapter opens at 0 too. It starts loading and returns at once, before any I/O.
    #[must_use]
    pub fn open(&self, chapter: ChapterId, page: Option<u32>) -> Screen {
        let start = Start { chapter, page };
        Screen::open(self.ports.clone(), &self.runtime, start)
    }
}
