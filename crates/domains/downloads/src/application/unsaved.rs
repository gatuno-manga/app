//! The chapters whose state the store refused to save (#997), as with a full disk.
//!
//! Such a record stays as it was, ready or running, so nothing may wait for it to change. The run
//! that met the refusal leaves the chapter alone, and ends once it has nothing else to do. The next
//! run reconciles and takes it again, at once the first time: one refusal may pass by itself. From
//! the second in a row it is left for a pause that grows as the one of a host does (#864), so that
//! the runs the shell starts for a queue with work do not ask the server for the same chapter again
//! and again.
//!
//! It lives in memory and is of a chapter of an owner. A save that works, and a request of the user,
//! end it.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tokio::time::Instant;

use crate::application::pauses::Paused;
use crate::domain::{Limits, Record};

/// Whether the run that is on met a refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Met {
    #[default]
    Before,
    Now,
}

#[derive(Debug, Default)]
struct Refusals {
    /// How many times in a row the state could not be saved.
    times: u32,
    met: Met,
    /// Until when the later runs leave the chapter.
    until: Option<Instant>,
}

impl Refusals {
    fn holds(&self, now: Instant) -> bool {
        self.met == Met::Now || self.until.is_some_and(|until| until > now)
    }
}

/// The refusals of this process.
#[derive(Debug, Default)]
pub(super) struct Unsaved(Mutex<HashMap<Paused, Refusals>>);

impl Unsaved {
    fn held(&self) -> MutexGuard<'_, HashMap<Paused, Refusals>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A run starts: it tries what the one before met, unless the pause is still on.
    pub(super) fn begin(&self) {
        self.held()
            .values_mut()
            .for_each(|each| each.met = Met::Before);
    }

    /// The state of a chapter could not be saved.
    pub(super) fn note(&self, chapter: Paused, limits: &Limits) {
        let mut held = self.held();
        let refusals = held.entry(chapter).or_default();
        let again = refusals.times.checked_sub(1);
        let pause = again.map(|before| limits.host_pause(before));
        refusals.until = pause.and_then(|pause| Instant::now().checked_add(pause));
        refusals.times = refusals.times.saturating_add(1);
        refusals.met = Met::Now;
        drop(held);
    }

    /// The store took a state of the chapter, or the user asked for another one.
    pub(super) fn forget(&self, chapter: &Paused) {
        self.held().remove(chapter);
    }

    /// Whether a ready chapter is to be left alone at `now`.
    pub(super) fn holds(&self, record: &Record, now: Instant) -> bool {
        let chapter = (record.owner.clone(), record.chapter.clone());
        self.held()
            .get(&chapter)
            .is_some_and(|each| each.holds(now))
    }
}
