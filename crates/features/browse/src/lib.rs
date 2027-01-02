//! The browse feature crate.
//!
//! # The books list (#445)
//!
//! [`Browse::open`] builds the [`Screen`] of the books list from a [`domain::Opening`]. The screen
//! owns the search text, the sort, the page-number pagination and the reload rules; Kotlin holds
//! presentation state only. Its state is [`domain::State`]: the books so far, the query, the
//! total and a [`domain::Load`]. A late subscriber gets the current state.
//!
//! - 20 books per page, newest added first by default (`BOOK-C1`); load more appends the next
//!   page and drops a book already listed.
//! - Refresh reloads from page 1 and keeps the books until the answer; a failed append is
//!   [`domain::Load::AppendFailed`], and only Retry asks again (`BOOK-C2`).
//! - A change of the search text empties the list at once and asks for page 1 after
//!   [`domain::DEBOUNCE`] of quiet (`BOOK-C3`, `BOOK-G3`); a change of the sort restarts at once
//!   (`BOOK-C4`). An answer to an older query never replaces a newer one.
//! - A change of the sensitive-content value reloads from page 1 (`BOOK-C9`); the rule itself is
//!   applied by `content`, which this crate sends no filter of its own to.
//! - `content` also takes hidden books out of an answer, because the server ignores the filter in
//!   a search (#821). A page left with none is not the end: the list goes on by itself for
//!   [`domain::HIDDEN_RUN`] pages in a row, then rests at [`domain::More::OnRequest`].
//! - A sign-out, a sign-in or a change of user empties the list and loads it again for the new
//!   scope; an answer that comes after the scope changed is dropped.
//! - A failure is a typed [`domain::Failure`], never text.
//!
//! # The filter, the layout and the launch intent (#577)
//!
//! - The filter is a typed value ([`domain::Filter`], `BOOK-C5`). The sheet edits a draft, which
//!   the list follows on Apply only; Clear empties the draft and Cancel forgets it. A year
//!   outside 1 to [`domain::LAST_YEAR`] is never sent, because the server refuses 0, and
//!   [`domain::Sheet::refused_year`] says so; neither is an id that is not in the lists sent.
//! - [`domain::State::active`] is one entry per applied value, with the names of the tags and
//!   authors from the lists of `content` (`BOOK-C6`); removing one restarts at once. The lists
//!   belong to the signed-in user: a change of user drops them, keeps the chosen ids and names
//!   them again from the lists of the new user.
//! - Each applied change restarts the list once, and one that asks for the same books not at all.
//! - With the sensitive-content setting at hidden no class is on offer and the chosen ones leave
//!   the filter and the draft; they do not come back with the setting.
//! - The layout and the column count are a choice of the device in the crate's own table
//!   ([`Browse::set`], `BOOK-C8`), read and written off the caller's thread;
//!   [`domain::State::layout`] is `None` until the read ends. Nothing is written before a read
//!   worked, and a read or write that failed is tried again on the next choice or screen (#822).
//! - A launch intent is an input and a command (`BOOK-C10`), applied unless its nonce is the one
//!   applied last. The caller saves [`domain::State::applied_launch`] and gives it back after
//!   process death. The focus it asks for stays in the state until the screen took it.
//!
//! # The reading position (#954)
//!
//! Each listed book says how far the user is in it ([`domain::State::readings`], `BOOK-C24`). The
//! books of the list are asked of `progress` all at once, after a page is published and after every
//! save, which loads no page. The values go with the books, so a user never sees another's.
//!
//! # Offline (#578)
//!
//! - The crate watches the reachability of `http` itself. [`domain::State::source`] says where the
//!   books come from, and [`domain::State::notice`] is what the list says of being offline:
//!   the saved books, the end of them, no match, nothing saved, or paging paused.
//! - Going offline reloads nothing (`BOOK-O2`). A refresh asks the server and, when no answer
//!   comes, shows the saved books. The request is the probe. What the app loads on its own while
//!   the server is known to be away comes from this device at once (#829).
//! - A list is of one source, that of its page 1. A saved page never continues a server list,
//!   which stays with paging paused and its own total (`BOOK-O3`), and a page of the server on a
//!   saved list starts it again. A page that times out while the server is there is a failed
//!   append.
//! - A reconnect reloads from page 1 what came from this device or found nothing on it, and keeps
//!   a server list (`BOOK-O5`). It repeats a request that timed out too, once; one that failed
//!   with an error of the server is left to Retry.
//! - Offline the filters run on the cache. The tag and author options say
//!   [`domain::Failure::Offline`] when they were never saved (`BOOK-O6`), and are asked for again
//!   on a reconnect while the sheet is open or a chip needs their names.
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
use gatuno_store::{Database, MigrationSet, Migrations, Tier};
use tokio::runtime::Handle;

use crate::adapters::{
    ContentBooks, ContentLabels, HttpReach, MIGRATIONS, SessionScope, StoredLayout, StoredPositions,
};
use crate::application::{Layouts, Ports, Screen};
use crate::domain::Opening;

/// What the browse object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The open store, migrated with [`Browse::set`].
    pub database: Arc<Database>,
    /// The books, the tags and the authors.
    pub content: Arc<Content>,
    /// The reading progress.
    pub progress: Arc<Progress>,
    /// The session whose scope the list is held under.
    pub session: Arc<Session>,
    /// The client whose reachability the list follows.
    pub http: Arc<Http>,
    /// The runtime the loads of the screens run on.
    pub runtime: Handle,
}

/// The browse feature object, built once by `gatuno-ffi` in tier order. It builds one [`Screen`]
/// per opened books list destination.
#[derive(Debug)]
pub struct Browse {
    ports: Ports,
    runtime: Handle,
}

impl Browse {
    /// Builds the object over `content`, the session and the store. It reads nothing.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let layout = Arc::new(StoredLayout::new(wiring.database));
        let ports = Ports {
            books: Arc::new(ContentBooks::new(Arc::clone(&wiring.content))),
            labels: Arc::new(ContentLabels::new(wiring.content)),
            layouts: Arc::new(Layouts::new(layout, wiring.runtime.clone())),
            positions: Arc::new(StoredPositions::new(
                wiring.progress,
                Arc::clone(&wiring.session),
            )),
            scope: Arc::new(SessionScope::new(wiring.session)),
            server: Arc::new(HttpReach::new(wiring.http)),
        };
        Self {
            ports,
            runtime: wiring.runtime,
        }
    }

    /// The screen of the books list on `opening`: a guest can open it (`BOOK-R1`). It starts
    /// loading and returns at once, before any I/O.
    #[must_use]
    pub fn open(&self, opening: Opening) -> Screen {
        Screen::open(self.ports.clone(), &self.runtime, opening)
    }
}

impl Migrations for Browse {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-browse", Tier::Feature, MIGRATIONS)
    }
}
