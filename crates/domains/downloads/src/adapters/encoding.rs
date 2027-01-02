//! How a [`State`] is spelled in the `downloads_chapters` columns, and back.

use crate::domain::{Failure, Progress, Queued, State, Waiting};

/// The columns that carry a state: its name, the waiting cause, the failure reason and the
/// progress.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Columns<'text> {
    pub(super) state: &'text str,
    pub(super) waiting: Option<&'text str>,
    pub(super) failure: Option<&'text str>,
    pub(super) finished: u32,
    pub(super) planned: u32,
}

/// The columns of a state.
pub(super) const fn encode(state: State) -> Columns<'static> {
    let progress = state.progress();
    let (name, waiting, failure) = match state {
        State::Queued(Queued::Ready) => ("queued", None, None),
        State::Queued(Queued::Waiting(cause)) => ("queued", Some(waiting_name(cause)), None),
        State::Running(_) => ("running", None, None),
        State::Paused => ("paused", None, None),
        State::Failed(why) => ("failed", None, Some(failure_name(why))),
        State::Done => ("done", None, None),
    };
    Columns {
        state: name,
        waiting,
        failure,
        finished: progress.finished(),
        planned: progress.planned(),
    }
}

/// The state of the columns, `None` for a spelling this version does not know.
pub(super) fn decode(columns: &Columns<'_>) -> Option<State> {
    match columns.state {
        "queued" => queued(columns.waiting),
        "running" => Some(State::Running(Progress::new(
            columns.finished,
            columns.planned,
        ))),
        "paused" => Some(State::Paused),
        "failed" => columns.failure.and_then(failure).map(State::Failed),
        "done" => Some(State::Done),
        _ => None,
    }
}

fn queued(waiting: Option<&str>) -> Option<State> {
    waiting.map_or(Some(State::QUEUED), held)
}

fn held(name: &str) -> Option<State> {
    cause(name).map(|found| State::Queued(Queued::Waiting(found)))
}

const fn waiting_name(cause: Waiting) -> &'static str {
    match cause {
        Waiting::UnmeteredNetwork => "unmetered_network",
        Waiting::Connection => "connection",
    }
}

fn cause(name: &str) -> Option<Waiting> {
    match name {
        "unmetered_network" => Some(Waiting::UnmeteredNetwork),
        "connection" => Some(Waiting::Connection),
        _ => None,
    }
}

const fn failure_name(why: Failure) -> &'static str {
    match why {
        Failure::SignInAgain => "sign_in_again",
        Failure::StorageFull => "storage_full",
        Failure::NotFound => "not_found",
        Failure::NoAccess => "no_access",
        Failure::TimedOut => "timed_out",
        Failure::Server => "server",
        Failure::Unknown => "unknown",
    }
}

fn failure(name: &str) -> Option<Failure> {
    match name {
        "sign_in_again" => Some(Failure::SignInAgain),
        "storage_full" => Some(Failure::StorageFull),
        "not_found" => Some(Failure::NotFound),
        "no_access" => Some(Failure::NoAccess),
        "timed_out" => Some(Failure::TimedOut),
        "server" => Some(Failure::Server),
        "unknown" => Some(Failure::Unknown),
        _ => None,
    }
}
