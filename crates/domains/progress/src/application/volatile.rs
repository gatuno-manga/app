//! What the sync keeps in memory only: who is reading, the rows the server refused and whose
//! turn it is to run. A new process starts with none of it.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_core::ChapterId;
use tokio::time::Instant;

use crate::application::openings::Openings;
use crate::domain::{ChapterProgress, Outcome, ReadMark, Sent, UserKey};

/// The revision of each row the server refused as invalid.
type Refused = HashMap<(UserKey, ChapterId), u64>;

fn refusal_of(user: &UserKey, sent: &Sent) -> ((UserKey, ChapterId), u64) {
    ((user.clone(), sent.row.chapter.clone()), sent.row.revision)
}

/// Sleeps until `next`, and asks nothing of the runtime when there is nothing to wait for.
async fn wait_until(next: Option<Instant>) {
    if let Some(next) = next {
        tokio::time::sleep_until(next).await;
    }
}

#[derive(Debug, Default)]
pub(super) struct Volatile {
    pub(super) openings: Arc<Openings>,
    /// Held by the run that is running.
    pub(super) turn: tokio::sync::Mutex<()>,
    /// Held while a run stores an answer and tells the readers, and while a move is saved.
    telling: Mutex<()>,
    refused: Mutex<Refused>,
    /// The marks the server failed on: they are sent after the others.
    failed: Mutex<HashSet<(UserKey, ChapterId)>>,
    /// When the last mark was sent on its own.
    single: Mutex<Option<Instant>>,
}

impl Volatile {
    /// Never held across an await, and never taken on the main thread.
    pub(super) fn telling(&self) -> MutexGuard<'_, ()> {
        self.telling.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn refused(&self) -> MutexGuard<'_, Refused> {
        self.refused.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether `row` is as the server refused it: it is not sent until it is saved again.
    pub(super) fn is_refused(&self, user: &UserKey, row: &ChapterProgress) -> bool {
        let key = (user.clone(), row.chapter.clone());
        self.refused().get(&key) == Some(&row.revision)
    }

    /// Notes the rows of `pushed` that were refused.
    pub(super) fn refuse(&self, user: &UserKey, pushed: &[(Sent, Outcome)]) {
        let rejected = pushed
            .iter()
            .filter(|(_, outcome)| *outcome == Outcome::Refused);
        let noted = rejected.map(|(sent, _)| refusal_of(user, sent));
        self.refused().extend(noted);
    }

    fn failed(&self) -> MutexGuard<'_, HashSet<(UserKey, ChapterId)>> {
        self.failed.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts the marks the server failed on after the others, so they hold none back.
    pub(super) fn failed_last(&self, user: &UserKey, marks: &mut [ReadMark]) {
        let failed = self.failed();
        marks.sort_by_key(|mark| failed.contains(&(user.clone(), mark.chapter.clone())));
        drop(failed);
    }

    /// Notes that the server failed on `marks`.
    pub(super) fn fail(&self, user: &UserKey, marks: &[ReadMark]) {
        let keys = marks
            .iter()
            .map(|mark| (user.clone(), mark.chapter.clone()));
        self.failed().extend(keys);
    }

    fn single(&self) -> MutexGuard<'_, Option<Instant>> {
        self.single.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until `gap` has passed since the last single mark, and counts this one as sent.
    pub(super) async fn pace(&self, gap: Duration) {
        let last = *self.single();
        let next = last.and_then(|last| last.checked_add(gap));
        wait_until(next.filter(|next| *next > Instant::now())).await;
        *self.single() = Some(Instant::now());
    }
}
