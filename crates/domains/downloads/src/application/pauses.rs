//! The pauses of the chapters whose files are on a host that cannot be reached while the server
//! answers (#864).
//!
//! Only the server feeds the reachability, so nothing tells when another host is back. Such a chapter
//! waits for the connection, and the gate would let it go at once, to plan and fail again. It is
//! let go after a pause instead, which doubles each time that ends the same way
//! ([`Limits::host_pause`]).
//!
//! A server that answers nothing but "too many requests" (`hold.rs`) is waited for in the same way, by
//! every chapter of the queue.
//!
//! A pause is of a chapter of an owner, and lives in memory: a new process tries once, when the shell
//! starts it. It is no state of the record and holds nothing else back: a chapter the user resumes
//! starts at once, and a change of the server lifts every pause, so that a chapter whose own server
//! was away never waits for one.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use gatuno_core::ChapterId;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::domain::{Limits, Owner, Record};

/// Whose chapter a pause is of.
pub(super) type Paused = (Owner, ChapterId);

#[derive(Debug, Default)]
struct Pause {
    /// How many times in a row the host could not be reached.
    times: u32,
    /// When the chapter may go on; none once the pause was lifted.
    until: Option<Instant>,
}

/// The pauses of this process.
#[derive(Debug, Default)]
pub(super) struct Pauses {
    held: Mutex<HashMap<Paused, Pause>>,
    added: watch::Sender<()>,
}

/// Returns at `moment`, never when there is none.
pub(super) async fn reach(moment: Option<Instant>) {
    match moment {
        Some(moment) => tokio::time::sleep_until(moment).await,
        None => std::future::pending().await,
    }
}

impl Pauses {
    fn held(&self) -> MutexGuard<'_, HashMap<Paused, Pause>> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Wakes when a pause was added, for who waits for the next one to pass.
    pub(super) fn subscribe(&self) -> watch::Receiver<()> {
        self.added.subscribe()
    }

    /// Pauses a chapter, for longer than the last time, and until `least` at least.
    pub(super) fn grow(&self, chapter: Paused, (limits, least): (&Limits, Option<Instant>)) {
        let mut held = self.held();
        let pause = held.entry(chapter).or_default();
        pause.until = Instant::now()
            .checked_add(limits.host_pause(pause.times))
            .max(least);
        pause.times = pause.times.saturating_add(1);
        drop(held);
        self.added.send_replace(());
    }

    /// The host answered, or the chapter ended: the next pause is a first one.
    pub(super) fn forget(&self, chapter: &Paused) {
        self.held().remove(chapter);
    }

    /// Lets every chapter go on now. How long the next pause is stays, so that a host that is still
    /// away is not asked more often.
    pub(super) fn lift(&self) {
        let mut held = self.held();
        held.values_mut().for_each(|pause| pause.until = None);
    }

    /// Whether a chapter is still to wait at `now`.
    pub(super) fn holds(&self, record: &Record, now: Instant) -> bool {
        let chapter = (record.owner.clone(), record.chapter.clone());
        let until = self.held().get(&chapter).and_then(|pause| pause.until);
        until.is_some_and(|until| until > now)
    }

    /// Whether the first pause passed, and not that another one was added.
    async fn step(&self, gated: Instant, added: &mut watch::Receiver<()>) -> bool {
        tokio::select! {
            () = reach(self.next_after(gated)) => true,
            _ = added.changed() => false,
        }
    }

    fn next_after(&self, gated: Instant) -> Option<Instant> {
        let still = |pause: &Pause| pause.until.filter(|until| *until > gated);
        self.held().values().filter_map(still).min()
    }
}

/// Waits until the first of the pauses that held at `gated` has passed; for ever when none did. The
/// moment is the one the chapters were gated with, so that a pause that passed since is not missed,
/// and one that had passed by then wakes nobody again. `added` is a receiver of
/// [`Pauses::subscribe`].
pub(super) async fn passed(pauses: &Pauses, gated: Instant, added: &mut watch::Receiver<()>) {
    while !pauses.step(gated, added).await {}
}
