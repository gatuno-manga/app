//! What the sync keeps in memory only: who is reading, the rows the server refused and whose
//! turn it is to run. A new process starts with none of it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ChapterId;

use crate::application::openings::Openings;
use crate::domain::{ChapterProgress, Outcome, Sent, UserKey};

/// The revision of each row the server refused as invalid.
type Refused = HashMap<(UserKey, ChapterId), u64>;

fn refusal_of(user: &UserKey, sent: &Sent) -> ((UserKey, ChapterId), u64) {
    ((user.clone(), sent.row.chapter.clone()), sent.row.revision)
}

#[derive(Debug, Default)]
pub(super) struct Volatile {
    pub(super) openings: Arc<Openings>,
    /// Held by the run that is running.
    pub(super) turn: tokio::sync::Mutex<()>,
    refused: Mutex<Refused>,
}

impl Volatile {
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
}
