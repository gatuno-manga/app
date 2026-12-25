//! The two groups of sections and their loads: what `content` and `progress` answer, put in the
//! state of the screen unless what was read is no longer valid when it arrives.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gatuno_content::{ContentError, Loaded, Origin};
use gatuno_core::{Ask, ErrorCode};
use gatuno_progress::UserKey;
use tokio::sync::watch;

use crate::application::feed::{Freshness, Group};
use crate::application::screen::Ports;
use crate::domain::{HomeBook, Reach, Section, SectionError, Sort, State};

/// The result of a list read, as the section it fills.
type Books = Result<Loaded<Vec<HomeBook>>, ContentError>;

/// The state, shared by the groups, the watches and the screen.
pub(super) type Shared = Arc<watch::Sender<State>>;

/// Featured, latest updates and recently added: two reads of the book lists of `content`.
#[derive(Debug)]
pub(super) struct Lists {
    pub(super) ports: Ports,
    pub(super) state: Shared,
    /// Counts the changes of the sensitive-content setting. A read that started under another
    /// count was filtered by another rule, so it is dropped.
    pub(super) rules: Arc<AtomicU64>,
}

impl Group for Lists {
    /// The value of the rule the reads started under, and the two reads.
    type Read = (u64, Books, Books);

    fn begin(&self) {
        self.state.send_if_modified(State::retry_lists);
    }

    async fn read(&self, ask: Ask) -> Self::Read {
        let rules = self.rules.load(Ordering::Acquire);
        let library = &self.ports.library;
        let (latest, recent) = tokio::join!(
            library.books(Sort::LATEST_UPDATES, ask),
            library.books(Sort::RECENTLY_ADDED, ask)
        );
        (rules, latest, recent)
    }

    fn publish(&self, (rules, latest, recent): Self::Read) -> Freshness {
        let freshness = freshness_of(&[&latest, &recent]);
        // The value is read with the state locked: a change after this finds the state as it is
        // put here.
        self.state
            .send_modify(|state| put_lists(state, (self, rules), (latest, recent)));
        freshness
    }
}

/// Puts what the two reads found in the state, unless the rule changed since they started.
fn put_lists(state: &mut State, (lists, rules): (&Lists, u64), reads: (Books, Books)) {
    if rules == lists.rules.load(Ordering::Acquire) {
        let reach = lists.ports.server.watch().current();
        let latest = section_of(&state.latest_updates, reads.0, reach);
        let recent = section_of(&state.recently_added, reads.1, reach);
        state.put_lists(latest, recent);
    }
}

fn freshness_of(reads: &[&Books]) -> Freshness {
    let from_server = |read: &&Books| matches!(read, Ok(loaded) if loaded.origin == Origin::Server);
    if reads.iter().all(from_server) {
        Freshness::Fresh
    } else {
        Freshness::Stale
    }
}

/// The section after a read: its books, or the books it had and why the read failed.
///
/// Saved books from a server that is there say that the refresh failed (`HOME-G3`): nothing else
/// on the page would, and no reconnect would renew them. While the server is away the offline
/// banner says it for the whole app.
fn section_of(current: &Section, read: Books, reach: Reach) -> Section {
    match read {
        Ok(loaded) if loaded.origin == Origin::Cache && reach == Reach::Reachable => {
            current.clone().loaded(loaded.value).failed(NO_ANSWER)
        }
        Ok(loaded) => current.clone().loaded(loaded.value),
        Err(error) => current.clone().failed(error_of(error)),
    }
}

/// A server that is there and did not answer in time.
const NO_ANSWER: SectionError = SectionError::Failed(ErrorCode::Transient);

const fn error_of(error: ContentError) -> SectionError {
    match error {
        ContentError::Offline => SectionError::Offline,
        ContentError::Failed(code) => SectionError::Failed(code),
    }
}

/// Continue reading: the recent books of `progress`, each read by id from `content`.
#[derive(Debug)]
pub(super) struct Continuing {
    pub(super) ports: Ports,
    pub(super) state: Shared,
}

/// What the read of continue reading found.
pub(super) struct Found {
    pub(super) books: Vec<HomeBook>,
    pub(super) freshness: Freshness,
}

impl Group for Continuing {
    /// The user the read was for, and what it found.
    type Read = (UserKey, Result<Found, SectionError>);

    fn begin(&self) {
        self.state
            .send_if_modified(|state| state.continue_reading.retried());
    }

    async fn read(&self, _: Ask) -> Self::Read {
        let user = self.ports.accounts.current();
        let found = read(&self.ports, &user).await;
        (user, found)
    }

    fn publish(&self, (user, found): Self::Read) -> Freshness {
        let freshness = found
            .as_ref()
            .map_or(Freshness::Stale, |each| each.freshness);
        let put = |state: &mut State| put_continue(state, (&self.ports, &user), found);
        self.state.send_modify(put);
        freshness
    }
}

/// Puts what the read found in the state, unless the user changed since it started.
fn put_continue(state: &mut State, who: (&Ports, &UserKey), found: Result<Found, SectionError>) {
    if who.0.accounts.current() == *who.1 {
        let section = state.continue_reading.clone();
        state.put_continue(settled(section, found));
    }
}

fn settled(section: Section, found: Result<Found, SectionError>) -> Section {
    match found {
        Ok(each) => section.loaded(each.books),
        Err(error) => section.failed(error),
    }
}

/// The books of the most recent progress of `user`. A book that is not saved and cannot be had
/// is left out and does not hide the section (`HOME-O1`).
async fn read(ports: &Ports, user: &UserKey) -> Result<Found, SectionError> {
    let recent = ports.recents.recent(user).await;
    let ids = recent.map_err(|_| SectionError::Failed(ErrorCode::Transient))?;
    let mut books = Vec::new();
    for book in &ids {
        books.extend(ports.library.book(book).await);
    }
    let freshness = whole(books.len(), ids.len());
    Ok(Found { books, freshness })
}

/// Fresh when every recent book was found.
const fn whole(found: usize, asked: usize) -> Freshness {
    if found == asked {
        Freshness::Fresh
    } else {
        Freshness::Stale
    }
}
