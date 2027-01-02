//! What the list does without the server (`BOOK-O2` to `BOOK-O6`).
//!
//! `content` answers a page from this device when the server does not answer, and says so. The
//! pages of the two sources do not line up, so a list is of one source: the one of its page 1. A
//! server list that meets a saved page stops there, with paging paused; a saved list that meets a
//! page of the server starts again.
//!
//! The paused state is the reachability of `http` and nothing else: a request can time out on a
//! server that is there, and then no word that it is back would ever come (#829). Such an append
//! fails, with Retry. A reconnect repeats once what ended without the server. That ends: since #814
//! a timeout does not move the reachability, only a server that is really away does.

use std::sync::Arc;

use gatuno_content::{BookPage, ContentError, Loaded, Origin};
use gatuno_core::ErrorCode;

use super::options;
use super::screen::{Current, Keep, Shared, ask_next, restart};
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
    /// The server is away: the list on screen stays as it is, with paging paused.
    Cut,
    /// The server is there and did not answer this page in time: the page failed.
    Slow,
    /// The list starts again from page 1.
    Restart,
}

/// Whether the server had no part in the answer.
pub(super) const fn without_server<T>(answer: &Result<Loaded<T>, ContentError>) -> bool {
    matches!(
        answer,
        Err(ContentError::Offline | ContentError::Failed(ErrorCode::Transient))
            | Ok(Loaded {
                origin: Origin::Cache | Origin::Limited,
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

/// Decides what to do with an answer. `listed` are the books on screen.
pub(super) fn judge(
    current: &Current,
    (page, since, listed): (u32, Since, usize),
    answer: &Result<Loaded<BookPage>, ContentError>,
) -> Verdict {
    if !without_server(answer) {
        let joins_saved = page > 1 && answer.is_ok() && is_of(current, Source::Cache);
        given(joins_saved.then_some(Source::Cache))
    } else if page > 1 && is_of(current, Source::Server) {
        unanswered(current.reach, since, listed)
    } else if since == Since::Reconnected {
        Verdict::Restart
    } else {
        Verdict::Take
    }
}

/// An answer of the server. It does not continue the saved books it `joins`.
const fn given(joins: Option<Source>) -> Verdict {
    match joins {
        Some(_) => Verdict::Restart,
        None => Verdict::Take,
    }
}

/// A later page of a server list that the server did not give.
const fn unanswered(reach: Reach, since: Since, listed: usize) -> Verdict {
    match (reach, since, listed) {
        (Reach::Reachable, Since::Same, _) => Verdict::Slow,
        // The pages so far had only hidden books: nothing is lost by starting on the saved ones.
        (_, _, 0) => Verdict::Restart,
        _ => Verdict::Cut,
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
        (0 | 1, Origin::Cache | Origin::Limited) => Found::Page(Source::Cache),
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
    // The books stay while page 1 loads again, and so does what was said of them.
    let kept = matches!(state.load, Load::Refreshing | Load::Failed(_))
        && state.notice == Some(Notice::EndOfSaved);
    if state.books.is_empty() {
        Notice::NoMatch
    } else if kept || state.load == Load::Ready(More::Exhausted) {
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
    match load {
        Load::AppendFailed(failure) if is_silence(failure) && !is_of(current, Source::Cache) => {
            ask_next(shared, current);
        }
        _ if ended_without(load, current) => restart(shared, current, Keep::Books),
        _ => {}
    }
}

/// Whether what is on screen came without the server. A first page in flight is judged when it
/// ends, and an error of the server is left to Retry.
fn ended_without(load: Load, current: &Current) -> bool {
    match load {
        Load::Loading | Load::Refreshing => false,
        Load::Failed(failure) => is_silence(failure),
        Load::AppendFailed(failure) => is_silence(failure) && is_of(current, Source::Cache),
        Load::Ready(_) | Load::LoadingMore => is_of(current, Source::Cache),
    }
}

/// Whether the server gave no answer.
const fn is_silence(failure: Failure) -> bool {
    matches!(
        failure,
        Failure::Offline | Failure::Code(ErrorCode::Transient)
    )
}
