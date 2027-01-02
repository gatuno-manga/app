//! The library feature crate: the downloads page (#986), which is the Biblioteca tab of v1.0.0.
//!
//! [`Library::open_downloads`] builds the [`Screen`] of the page: every book with a download of the
//! user, with its counts and size, the space they take, what runs now and what failed, and the
//! actions on one book or on all. The crate stores nothing: the records are of `downloads`, and the
//! titles and covers of the cached books of `content`.
//!
//! - Everything it shows is on this device, so it works with the server unreachable, and for a guest,
//!   who can have downloads (`DOWN-G6`).
//! - A download is of its user. The page follows the session: when the user changes, what it
//!   showed goes at once and the downloads of the new user are read. An action is held to the
//!   session it was asked in.
//! - One query reads the counts and sizes of every book, and one the titles. A record changes with
//!   every file that ends, so those changes are read at most once per [`application::PACE`].
//! - The size of a book is that of its finished files, whatever the state of their chapters: what it
//!   takes on the device. So the sum of the rows is the total, and a delete frees what it says,
//!   unless another user of the device has the same chapters, whose files stay. The saved part of a
//!   file that was cut off is not counted: it is on the disk only, so a delete can free more.
//! - The rows keep their order while sizes grow ([`domain::Arrangement`]).
//! - A book the cache has no more shows without a title, and every action works on it.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_content::Content;
use gatuno_downloads::Downloads;
use gatuno_http::Http;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{DownloadShelf, ShelfChanges};
pub use crate::application::{Ports, Screen};
use crate::domain::Sort;

/// What the library object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The download records, and the actions on them.
    pub downloads: Arc<Downloads>,
    /// The cached books.
    pub content: Arc<Content>,
    /// The session, whose user the page shows.
    pub session: Arc<Session>,
    /// The client, whose reachability says what the queue waits for.
    pub http: Arc<Http>,
    /// The runtime the tasks of the pages run on.
    pub runtime: Handle,
}

/// The library feature object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Library {
    ports: Ports,
    runtime: Handle,
}

impl Library {
    /// Builds the object.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let shelf = DownloadShelf {
            downloads: Arc::clone(&wiring.downloads),
            content: wiring.content,
            session: Arc::clone(&wiring.session),
            http: Arc::clone(&wiring.http),
        };
        let changes = ShelfChanges {
            downloads: wiring.downloads,
            session: wiring.session,
            http: wiring.http,
        };
        Self {
            ports: Ports {
                shelf: Arc::new(shelf),
                changes: Arc::new(changes),
            },
            runtime: wiring.runtime,
        }
    }

    /// The downloads page, sorted by `sort`. It returns with the loading state, before any I/O.
    #[must_use]
    pub fn open_downloads(&self, sort: Sort) -> Screen {
        Screen::open(self.ports.clone(), &self.runtime, sort)
    }
}
