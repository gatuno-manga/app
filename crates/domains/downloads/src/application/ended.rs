//! The chapters a run of the queue ended, for the one notification it leaves (`DOWN-C10`, #826).
//!
//! What counts as a run here is what a reader sees as one: it goes on until the queue ended, which
//! is when no chapter is queued, held or running. A stop by the time limit, the Worker that takes
//! over from the service, and the short runs of a held queue are parts of it, so the counts are
//! kept between them; a chapter added meanwhile is counted with the rest. The counts are of the
//! session they were made in, and live in memory: a process that starts again counts from there,
//! as v0.4.1 did.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use gatuno_core::{ChapterId, RequestScope};

use crate::domain::State;

/// How many chapters a run finished and how many failed in it. Each chapter is counted once, with
/// its last end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ended {
    /// Chapters done.
    pub done: u32,
    /// Chapters failed.
    pub failed: u32,
}

impl Ended {
    const fn with(self, end: End) -> Self {
        match end {
            End::Done => Self {
                done: self.done.saturating_add(1),
                ..self
            },
            End::Failed => Self {
                failed: self.failed.saturating_add(1),
                ..self
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Done,
    Failed,
}

const fn end_of(state: State) -> Option<End> {
    match state {
        State::Done => Some(End::Done),
        State::Failed(_) => Some(End::Failed),
        _ => None,
    }
}

/// Whether the engine runs the queue now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Phase {
    #[default]
    Quiet,
    Live,
}

#[derive(Debug, Default)]
struct Counts {
    scope: Option<RequestScope>,
    phase: Phase,
    ends: HashMap<ChapterId, End>,
}

/// The ends an earlier part counted, when it was of the session of `scope`.
fn ends_of(before: Counts, scope: &RequestScope) -> HashMap<ChapterId, End> {
    if before.scope.as_ref() == Some(scope) {
        before.ends
    } else {
        HashMap::new()
    }
}

/// The ends counted since the queue last ended.
#[derive(Debug, Default)]
pub(super) struct Counting(Mutex<Counts>);

impl Counting {
    fn counts(&self) -> MutexGuard<'_, Counts> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The engine starts to run the queue under `scope`. What an earlier part counted stays when
    /// it is of the same session.
    pub(super) fn begin(&self, scope: &RequestScope) {
        let mut counts = self.counts();
        let before = std::mem::take(&mut *counts);
        *counts = Counts {
            scope: Some(scope.clone()),
            phase: Phase::Live,
            ends: ends_of(before, scope),
        };
    }

    /// The engine stopped running the queue.
    pub(super) fn rest(&self) {
        self.counts().phase = Phase::Quiet;
    }

    /// A chapter took a state: an end is counted, and one that is active again is not ended any
    /// more. A chapter that is deleted takes no state, so its end stays counted.
    pub(super) fn note(&self, chapter: &ChapterId, state: State) {
        let ends = &mut self.counts().ends;
        match end_of(state) {
            Some(end) => ends.insert(chapter.clone(), end),
            None => ends.remove(chapter),
        };
    }

    /// Whether counts are kept from a part that is over, so that a chapter queued now is of
    /// another run if the queue ended since.
    pub(super) fn is_left_over(&self) -> bool {
        let counts = self.counts();
        counts.phase == Phase::Quiet && !counts.ends.is_empty()
    }

    /// The counts, which start again from none.
    pub(super) fn take(&self) -> Ended {
        let ends = std::mem::take(&mut self.counts().ends);
        ends.into_values().fold(Ended::default(), Ended::with)
    }
}
