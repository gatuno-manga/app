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
//! # The download actions (#464)
//!
//! They are commands of the same object, over `downloads`, which owns the queue and the files;
//! the crate stores nothing of them either.
//!
//! - Each row says what a tap does ([`domain::Tap`], `DOWN-C1`) and [`domain::Details::shelf`]
//!   says the rest: the selection with what each action fits (`DOWN-C4`), the strip (`DOWN-C5`),
//!   the options of the book and what a delete would take away. All of it counts the states the
//!   rows show, read once from the records.
//! - [`Screen::act_on_chapter`], [`Screen::act_on_selection`] and [`Screen::act_on_book`] take the
//!   action by name. An action a chapter is past does nothing, so a repeated one is harmless.
//! - An order over many chapters is one change of the state, one chapter that fails does not stop
//!   the others, and it stops at the first chapter it reaches after the session ended.
//! - A guest downloads as a user does (`DOWN-G6`). Only the automatic download needs an account,
//!   since no check of new chapters runs without one (`DOWN-C17`).
//! - Offline, chapters are queued and wait for the connection; the whole book is not available
//!   ([`domain::DownloadAll::NeedsServer`], `DOWN-O2`).
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_content::Content;
use gatuno_core::BookId;
use gatuno_downloads::{AutoDownload, Downloads};
use gatuno_http::Http;
use gatuno_progress::Progress;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{ContentLibrary, DownloadDesk, JoinChanges, StoredReadings};
pub use crate::application::{Ports, Screen};

/// What the book-details object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The books and chapters.
    pub content: Arc<Content>,
    /// The download records, and the actions on them.
    pub downloads: Arc<Downloads>,
    /// The automatic download of the new chapters of a book.
    pub automatic: Arc<AutoDownload>,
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
            desk: Arc::new(DownloadDesk {
                downloads: Arc::clone(&wiring.downloads),
                automatic: Arc::clone(&wiring.automatic),
                session: Arc::clone(&wiring.session),
                http: Arc::clone(&wiring.http),
            }),
            changes: Arc::new(JoinChanges {
                progress: wiring.progress,
                downloads: wiring.downloads,
                automatic: wiring.automatic,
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
