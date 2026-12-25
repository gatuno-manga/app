//! The browse feature crate.
//!
//! # The books list (#445)
//!
//! [`Browse::open`] builds the [`Screen`] of the books list from a [`domain::Query`]. The screen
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
//! - A sign-out, a sign-in or a change of user empties the list and loads it again for the new
//!   scope; an answer that comes after the scope changed is dropped. What `content` answers from
//!   its cache is taken as the current user's: right after an offline sign-out that can still be
//!   the previous user's rows, until #804 is fixed there.
//! - A failure is a typed [`domain::Failure`], never text.
//!
//! The filter, the layout and the launch intent are #577; the offline and reconnect states are
//! #578.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_content::Content;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{ContentBooks, SessionScope};
use crate::application::{Ports, Screen};
use crate::domain::Query;

/// What the browse object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The books.
    pub content: Arc<Content>,
    /// The session whose scope the list is held under.
    pub session: Arc<Session>,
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
    /// Builds the object over `content` and the session.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let ports = Ports {
            books: Arc::new(ContentBooks::new(wiring.content)),
            scope: Arc::new(SessionScope::new(wiring.session)),
        };
        Self {
            ports,
            runtime: wiring.runtime,
        }
    }

    /// The screen of the books list on `query`: a guest can open it (`BOOK-R1`). It starts
    /// loading and returns at once, before any I/O.
    #[must_use]
    pub fn open(&self, query: Query) -> Screen {
        Screen::open(self.ports.clone(), &self.runtime, query)
    }
}
