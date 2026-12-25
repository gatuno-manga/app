//! The book-details feature crate.
//!
//! # The book details screen (#449)
//!
//! [`BookDetails::open`] builds the [`Screen`] of a book details destination from a book id. The
//! crate stores nothing: the book and its chapters come from `content` (network first, the cache
//! offline), each chapter's read state from `progress` and its download state from `downloads`.
//! The state, [`domain::State`], is the join of the three, rebuilt when `progress` or
//! `downloads` change, without asking `content` for the list again.
//!
//! - The book fields (`BOOK-C12`), and where the book and the chapters came from
//!   ([`domain::Source`]), so the screen can say it shows offline data.
//! - The chapter list is paged by cursor (`BOOK-C14`): the commands are [`Screen::load_more`],
//!   [`Screen::set_order`] (which fetches again from the start) and [`Screen::retry`]. A list
//!   read from the cache is never reported as whole ([`domain::Paging::Cached`], `BOOK-O7`).
//! - Each chapter row carries its read state and the page to open it at, whether it can be
//!   opened (`BOOK-C15`) and its download state; the primary action is start or continue
//!   (`BOOK-C13`, [`domain::decide`]).
//! - When the server answers again after it did not, what this device answered in its place is
//!   renewed once, and stays on screen until then (#829).
//! - A failure is typed ([`domain::Failure`]): an unknown book is `NotFound` (`BOOK-R3`), a book
//!   never opened and unreachable is `Offline` (`BOOK-O7`), never raw text (`BOOK-G5`).
//!
//! The screen is opened in a session scope. When the session changes (a sign-out, a sign-in,
//! another user) it stops reading, shows `Failed` with the shared code `SessionEnded` and takes
//! no more commands, so nothing of one user is shown to another.
//!
//! The download actions are another task's (#464). Other features never depend on this crate;
//! `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_content::Content;
use gatuno_core::BookId;
use gatuno_downloads::Downloads;
use gatuno_http::Http;
use gatuno_progress::Progress;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{ContentLibrary, DownloadStates, JoinChanges, StoredReadings};
pub use crate::application::{Ports, Screen};

/// What the book-details object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The books and chapters.
    pub content: Arc<Content>,
    /// The download records, read.
    pub downloads: Arc<Downloads>,
    /// The reading progress, read.
    pub progress: Arc<Progress>,
    /// The session whose scope a screen is opened in.
    pub session: Arc<Session>,
    /// The client, whose reachability says when to ask again.
    pub http: Arc<Http>,
    /// The runtime the loads of the screens run on.
    pub runtime: Handle,
}

/// The book-details feature object, built once by `gatuno-ffi` in tier order. It builds one
/// [`Screen`] per opened destination.
#[derive(Debug)]
pub struct BookDetails {
    ports: Ports,
    runtime: Handle,
}

impl BookDetails {
    /// Builds the object over `content`, `progress` and `downloads`.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let ports = Ports {
            library: Arc::new(ContentLibrary::new(wiring.content)),
            readings: Arc::new(StoredReadings::new(Arc::clone(&wiring.progress))),
            states: Arc::new(DownloadStates::new(Arc::clone(&wiring.downloads))),
            changes: Arc::new(JoinChanges {
                progress: wiring.progress,
                downloads: wiring.downloads,
                session: wiring.session,
                http: wiring.http,
            }),
        };
        Self {
            ports,
            runtime: wiring.runtime,
        }
    }

    /// The screen of the destination of `book`: a guest can open it. It starts loading and
    /// returns at once, before any I/O.
    #[must_use]
    pub fn open(&self, book: BookId) -> Screen {
        Screen::open(self.ports.clone(), &self.runtime, book)
    }
}
