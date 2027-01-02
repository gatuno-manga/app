//! The two groups of sections and their loads: what `content` and `progress` answer, put in the
//! state of the screen unless what was read is no longer valid when it arrives.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gatuno_content::{ContentError, Loaded, Origin};
use gatuno_core::{Ask, BookId, ErrorCode};
use gatuno_progress::UserKey;
use tokio::sync::Notify;

use crate::application::board::Board;
use crate::application::feed::{Freshness, Group};
use crate::application::recency::Seen;
use crate::application::screen::Ports;
use crate::domain::{HomeBook, Reach, Section, SectionError, Sort, State};

/// The result of a list read, as the section it fills.
type Books = Result<Loaded<Vec<HomeBook>>, ContentError>;

/// The state, shared by the groups, the watches and the screen.
pub(super) type Shared = Arc<Board>;

/// Featured, latest updates and recently added: two reads of the book lists of `content`.
#[derive(Debug)]
pub(super) struct Lists {
    pub(super) ports: Ports,
    pub(super) state: Shared,
    /// Counts the changes of the sensitive-content setting. A read that started under another
    /// count was filtered by another rule, so it is dropped.
    pub(super) rules: Arc<AtomicU64>,
    /// Told when the books are published.
    pub(super) listed: Arc<Notify>,
}

impl Group for Lists {
    /// The value of the rule the reads started under, and the two lists.
    type Read = (u64, Listed, Listed);

    fn begin(&self) -> bool {
        self.state.change(State::retry_lists)
    }

    async fn read(&self, ask: Ask) -> Self::Read {
        let rules = self.rules.load(Ordering::Acquire);
        let (latest, recent) = tokio::join!(
            self.list(Sort::LATEST_UPDATES, ask),
            self.list(Sort::RECENTLY_ADDED, ask)
        );
        (rules, latest, recent)
    }

    fn publish(&self, (rules, latest, recent): Self::Read) -> Freshness {
        let freshness = freshness_of(&[&latest.books, &recent.books]);
        // The value is read with the state locked: a change after this finds the state as it is
        // put here.
        self.state
            .put(|state| put_lists(state, (self, rules), (latest, recent)));
        self.listed.notify_one();
        freshness
    }
}

/// What the read of one list found.
pub(super) struct Listed {
    books: Books,
    /// The saved books of the list, read when the server answered with an error of its own.
    saved: Vec<HomeBook>,
}

impl Lists {
    /// Reads a list. A server error is no reason to show nothing after a restart, so the saved
    /// books are read for it (`HOME-C10`). "Not signed in", "no access" and "not found" are about
    /// what was asked for, and saved books would hide them.
    async fn list(&self, sort: Sort, ask: Ask) -> Listed {
        let library = &self.ports.library;
        let books = library.books(sort, ask).await;
        let saved = match books {
            Err(ContentError::Failed(ErrorCode::ServerError)) => library.saved_list(sort).await,
            _ => Vec::new(),
        };
        Listed { books, saved }
    }
}

/// The section after the read of a list. Saved books stand in only where the section has none:
/// one that has books keeps them.
fn listed_section(current: &Section, read: Listed, reach: Reach) -> Section {
    let standing = if current.books.is_empty() {
        current.clone().keeping(read.saved)
    } else {
        current.clone()
    };
    section_of(&standing, read.books, reach)
}

/// Puts what the two reads found in the state, unless the rule changed since they started.
fn put_lists(state: &mut State, (lists, rules): (&Lists, u64), reads: (Listed, Listed)) {
    if rules == lists.rules.load(Ordering::Acquire) {
        let reach = lists.ports.server.watch().current();
        let latest = listed_section(&state.latest_updates, reads.0, reach);
        let recent = listed_section(&state.recently_added, reads.1, reach);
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
/// banner says it for the whole app. Saved books after "too many requests" say just that.
fn section_of(current: &Section, read: Books, reach: Reach) -> Section {
    match read {
        Ok(loaded) if loaded.origin == Origin::Cache && reach == Reach::Reachable => {
            current.clone().loaded(loaded.value).failed(NO_ANSWER)
        }
        Ok(loaded) if loaded.origin == Origin::Limited => {
            current.clone().loaded(loaded.value).failed(LIMITED)
        }
        Ok(loaded) => current.clone().loaded(loaded.value),
        Err(error) => current.clone().failed(error_of(error)),
    }
}

/// A server that is there and did not answer in time.
const NO_ANSWER: SectionError = SectionError::Failed(ErrorCode::Transient);

/// A server that is there and said "too many requests".
const LIMITED: SectionError = SectionError::Failed(ErrorCode::TooManyRequests);

const fn error_of(error: ContentError) -> SectionError {
    match error {
        ContentError::Offline => SectionError::Offline,
        ContentError::Failed(code) => SectionError::Failed(code),
    }
}

/// Continue reading: the recent books of `progress`, all asked of `content` in one request
/// (`HOME-C22`).
#[derive(Debug)]
pub(super) struct Continuing {
    pub(super) ports: Ports,
    pub(super) state: Shared,
    /// Told when the books are published.
    pub(super) listed: Arc<Notify>,
    /// The books it was last read for and its publications, so that a save made during a load is
    /// looked at again.
    pub(super) seen: Arc<Seen>,
}

/// What the read of continue reading found.
pub(super) struct Found {
    /// The saved ones of the recent books, which stay when the request fails.
    saved: Vec<HomeBook>,
    /// The recent books after the request.
    books: Books,
}

impl Group for Continuing {
    /// The user the read was for, and what it found.
    type Read = (UserKey, Result<Found, SectionError>);

    fn begin(&self) -> bool {
        self.state.change(|state| state.continue_reading.retried())
    }

    async fn read(&self, ask: Ask) -> Self::Read {
        let user = self.ports.accounts.current();
        let found = self.find(&user, ask).await;
        (user, found)
    }

    fn publish(&self, (user, found): Self::Read) -> Freshness {
        let freshness = found
            .as_ref()
            .map_or(Freshness::Stale, |each| freshness_of(&[&each.books]));
        let reach = self.ports.server.watch().current();
        self.put(&user, |section| settled(section, found, reach));
        self.seen.published();
        freshness
    }
}

impl Continuing {
    /// The books of the most recent progress of `user`, the newest first. The saved ones are shown
    /// while the request runs.
    async fn find(&self, user: &UserKey, ask: Ask) -> Result<Found, SectionError> {
        let recent = self.ports.recents.recent(user).await;
        let ids = recent.map_err(|_| SectionError::Failed(ErrorCode::Transient))?;
        self.seen.reads(&ids);
        let library = &self.ports.library;
        let saved = library.saved(&ids).await;
        self.put(user, |section| section.meanwhile(saved.clone()));
        let asked = library.by_ids(&ids, ask).await;
        let books = asked.map(|loaded| Loaded {
            value: in_order(&ids, &[&loaded.value, &saved]),
            origin: loaded.origin,
        });
        Ok(Found { saved, books })
    }

    /// Changes the section, unless the user is not `user` any more.
    fn put(&self, user: &UserKey, change: impl FnOnce(Section) -> Section) {
        self.state
            .change(|state| self.ports.accounts.current() == *user && replaced(state, change));
        // Also when the books are the same: the answer can say more of how far the user is.
        self.listed.notify_one();
    }
}

/// Puts what `change` makes of continue reading in the state. Answers whether that is another.
fn replaced(state: &mut State, change: impl FnOnce(Section) -> Section) -> bool {
    let next = change(state.continue_reading.clone());
    let differs = next != state.continue_reading;
    state.put_continue(next);
    differs
}

/// The book of each id from the first of `sources` that has it. One that none has is left out:
/// the server does not let the user see it and it is not saved (`HOME-O1`). A saved one stays,
/// because the answer can be 3 minutes old and the book can be read from this device.
fn in_order(ids: &[BookId], sources: &[&Vec<HomeBook>]) -> Vec<HomeBook> {
    let find = |wanted: &BookId| {
        let mut books = sources.iter().copied().flatten();
        books.find(|book| book.book_id == *wanted).cloned()
    };
    ids.iter().filter_map(find).collect()
}

fn settled(section: Section, found: Result<Found, SectionError>, reach: Reach) -> Section {
    match found {
        Ok(each) => section_of(&section.keeping(each.saved), each.books, reach),
        Err(error) => section.failed(error),
    }
}
