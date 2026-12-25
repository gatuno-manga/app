//! What the list does without the server (`BOOK-O2` to `BOOK-O6`).
//!
//! `content` answers a page from this device when the server cannot be reached, and says so. The
//! pages of the two sources do not line up, so a list is of one source: the one of its page 1. A
//! server list that meets a saved page stops there, with paging paused; a saved list that meets a
//! page of the server starts again.
//!
//! The reachability of `http` only marks a server list as paused and says when to try again. A
//! reconnect repeats what ended without the server and nothing else: a request that timed out can
//! itself be what makes the value move, so repeating it could go on for ever. It is left to Retry.

use std::sync::Arc;

use gatuno_content::{BookPage, ContentError, Loaded, Origin};

use super::options;
use super::screen::{Current, Keep, Shared, restart};
use crate::domain::{Failure, Load, More, Notice, Reach, Source, State};

/// What the last answer to page 1 was. A failure that is not "offline" leaves it as it was while
/// books are listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Found {
    /// None yet for this query, or a failure with no book listed.
    Nothing,
    /// Books, or none that match, of a source.
    Page(Source),
    /// Offline, and no book was ever saved.
    NothingSaved,
}

/// What to do with the answer to a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Verdict {
    /// It goes in the list, or its failure in the state.
    Take,
    /// It cannot continue the server list on screen, which stays as it is.
    Cut,
    /// The list starts again from page 1.
    Restart,
}

/// Whether the server had no part in the answer.
pub(super) const fn without_server<T>(answer: &Result<Loaded<T>, ContentError>) -> bool {
    matches!(
        answer,
        Err(ContentError::Offline)
            | Ok(Loaded {
                origin: Origin::Cache,
                ..
            })
    )
}

/// Whether the server was found to answer again after a request had started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Since {
    /// It was not.
    Same,
    /// It was, so an answer without the server is out of date.
    Reconnected,
}

/// Takes note of what the answer says of the server, and decides what to do with it. `listed`
/// are the books on screen.
pub(super) fn judge(
    current: &mut Current,
    (page, since, listed): (u32, Since, usize),
    answer: &Result<Loaded<BookPage>, ContentError>,
) -> Verdict {
    if without_server(answer) {
        silent(current, since);
        without(current, (page, since, listed))
    } else if page > 1 && answer.is_ok() && is_of(current, Source::Cache) {
        Verdict::Restart
    } else {
        Verdict::Take
    }
}

/// The server had no part in an answer. `http` says it too, but its watcher may not have run yet.
fn silent(current: &mut Current, since: Since) {
    if since == Since::Same {
        current.reach = Reach::Unreachable;
    }
}

fn without(current: &Current, (page, since, listed): (u32, Since, usize)) -> Verdict {
    let joins_server = page > 1 && is_of(current, Source::Server);
    match (joins_server, since) {
        (true, _) if listed > 0 => Verdict::Cut,
        // The pages so far had only hidden books: nothing is lost by starting on the saved ones.
        (true, _) | (false, Since::Reconnected) => Verdict::Restart,
        (false, Since::Same) => Verdict::Take,
    }
}

fn is_of(current: &Current, source: Source) -> bool {
    current.found == Found::Page(source)
}

/// What a failed page leaves. The books of an earlier answer stay, and so does what they are.
pub(super) const fn found_after(current: Found, listed: usize, failure: Failure) -> Found {
    match (listed, failure) {
        (0, Failure::Offline) => Found::NothingSaved,
        (0, Failure::Code(_)) => Found::Nothing,
        _ => current,
    }
}

/// What a page leaves: page 1 decides the source of the list.
pub(super) const fn found_with(current: Found, page: u32, origin: Origin) -> Found {
    match (page, origin) {
        (0 | 1, Origin::Server) => Found::Page(Source::Server),
        (0 | 1, Origin::Cache) => Found::Page(Source::Cache),
        _ => current,
    }
}

/// Writes where the books come from and what the list says of being offline. Everything that
/// changes the load, the books or the reachability ends here, in the same change of the state.
pub(super) fn mark(state: &mut State, current: &Current) {
    state.source = match current.found {
        Found::Page(source) => Some(source),
        Found::Nothing | Found::NothingSaved => None,
    };
    state.notice = notice_of(state, current);
}

fn notice_of(state: &State, current: &Current) -> Option<Notice> {
    match current.found {
        Found::Nothing => None,
        Found::NothingSaved => Some(Notice::NothingSaved),
        Found::Page(Source::Cache) => Some(saved_notice(state)),
        Found::Page(Source::Server) => {
            let paused = current.reach == Reach::Unreachable && !state.books.is_empty();
            paused.then_some(Notice::PagingPaused)
        }
    }
}

fn saved_notice(state: &State) -> Notice {
    if state.books.is_empty() {
        Notice::NoMatch
    } else if state.load == Load::Ready(More::Exhausted) {
        Notice::EndOfSaved
    } else {
        Notice::Saved
    }
}

/// Follows the reachability. Going offline reloads nothing (`BOOK-O2`); coming back repeats what
/// ended without the server (`BOOK-O5`).
pub(super) fn turned(shared: &Arc<Shared>, current: &mut Current, reach: Reach) {
    current.reach = reach;
    if reach == Reach::Reachable {
        current.reconnects = current.reconnects.saturating_add(1);
        options::reconnected(shared, current);
        repeat(shared, current);
    }
    shared.state.send_if_modified(|state| {
        let before = (state.source, state.notice);
        mark(state, current);
        before != (state.source, state.notice)
    });
}

fn repeat(shared: &Arc<Shared>, current: &mut Current) {
    let load = shared.state.borrow().load;
    if ended_without(load, current) {
        restart(shared, current, Keep::Books);
    }
}

/// Whether what is on screen came without the server. A first page in flight is judged when it
/// ends.
fn ended_without(load: Load, current: &Current) -> bool {
    match load {
        Load::Failed(Failure::Offline) => true,
        Load::Loading
        | Load::Refreshing
        | Load::Failed(Failure::Code(_))
        | Load::AppendFailed(Failure::Code(_)) => false,
        Load::Ready(_) | Load::LoadingMore | Load::AppendFailed(Failure::Offline) => {
            is_of(current, Source::Cache)
        }
    }
}
