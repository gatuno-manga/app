//! The home feature crate.
//!
//! [`Home::open`] builds the [`Screen`] of the home: featured, latest updates, recently added
//! and continue reading (#441). It reads the book lists through `content`, which owns the books,
//! their cache and the sensitive-content rule (`HOME-C19`), and the recent progress through
//! `progress`; this crate keeps a copy of neither.
//!
//! - Featured is the first 5 books of latest updates (`HOME-C2`); latest updates and recently
//!   added hold 12 books, newest first, and say their sort as plain values (`HOME-C6`,
//!   `HOME-C7`). Continue reading holds up to 10 books, a guest's from the rows of the device,
//!   exempt from the sensitive-content rule (`HOME-C8`, `HOME-C20`). Its books come in one
//!   request (`HOME-C22`); the saved ones show until it ends and stay when it fails.
//! - A section is loading only before its first load ends; later loads are silent, and one that
//!   fails keeps the books and says why in [`domain::Section::error`] (`HOME-C10`, `HOME-G3`).
//!   A section that is empty and not loading is [`domain::Visibility::Hidden`].
//! - The screen loads when it is built, and again when `http` says the server answers (`HOME-C12`,
//!   `HOME-O4`), when the user of `session` changes, and, for the three lists, when the
//!   sensitive-content setting changes. A load in flight is joined, or followed by one fresh
//!   load when it only read the cache or failed. Nothing in Kotlin tells it to reload.
//! - A change of user also sends the three lists back to loading: `content` has the server
//!   filter them by the weight of the user, and the sign-out sequence clears only the tag and
//!   author lists, not the books.
//! - The page status stays loading while both lists are empty and continue reading is loading.
//! - A save that changes which books were read last loads continue reading again.
//! - Each book of a section says how far the user is in it ([`domain::State::readings`],
//!   `HOME-C21`). The books of all the sections are asked of `progress` at once, after a section is
//!   published and after every save, which reloads no list. A user never sees another's.
//! - A write of a load is dropped when the user or the rule it read under changed since.
//!
//! [`Home::open_latest_reads`] builds the [`LatestScreen`] of the reading history (#132), behind
//! "View all" of continue reading: one entry per book and day from `progress`, with the titles,
//! covers and chapter numbers of `content`.
//!
//! Continue reading is also there for a guest with reading on this device (`HOME-C8`, amended).
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_content::Content;
use gatuno_http::Http;
use gatuno_progress::Progress;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{
    ContentCovers, ContentLibrary, HttpReach, SessionAccounts, StoredHistory, StoredPositions,
    StoredRecents,
};
pub use crate::application::{LatestPorts, LatestScreen, LatestWatch, Ports, Screen};

/// What the home object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The books.
    pub content: Arc<Content>,
    /// The reading progress.
    pub progress: Arc<Progress>,
    /// The session, whose auth state the screen watches.
    pub session: Arc<Session>,
    /// The client, for whether the server answers.
    pub http: Arc<Http>,
    /// The runtime the loads of the screens run on.
    pub runtime: Handle,
}

/// The home feature object, built once by `gatuno-ffi` in tier order. It builds one [`Screen`]
/// per home destination.
#[derive(Debug)]
pub struct Home {
    ports: Ports,
    latest: LatestPorts,
    runtime: Handle,
}

impl Home {
    /// Builds the object over `content`, `progress`, `session` and `http`.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let latest = LatestPorts {
            history: Arc::new(StoredHistory::new(Arc::clone(&wiring.progress))),
            covers: Arc::new(ContentCovers::new(Arc::clone(&wiring.content))),
            accounts: Arc::new(SessionAccounts::new(Arc::clone(&wiring.session))),
            server: Arc::new(HttpReach::new(Arc::clone(&wiring.http))),
        };
        let ports = Ports {
            library: Arc::new(ContentLibrary::new(wiring.content)),
            recents: Arc::new(StoredRecents::new(Arc::clone(&wiring.progress))),
            positions: Arc::new(StoredPositions::new(wiring.progress)),
            accounts: Arc::new(SessionAccounts::new(wiring.session)),
            server: Arc::new(HttpReach::new(wiring.http)),
        };
        Self {
            ports,
            latest,
            runtime: wiring.runtime,
        }
    }

    /// The screen of the home destination. It takes no input and starts loading at once; it
    /// returns before any I/O.
    #[must_use]
    pub fn open(&self) -> Screen {
        Screen::open(&self.ports, &self.runtime)
    }

    /// The screen of the reading history. It takes no input and reads at once; it returns before
    /// any I/O.
    #[must_use]
    pub fn open_latest_reads(&self) -> LatestScreen {
        LatestScreen::open(&self.latest, &self.runtime)
    }
}
