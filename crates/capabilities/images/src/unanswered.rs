//! The images whose last download got no answer, and when each may be asked for again (#865).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use gatuno_core::ServerPresence;
use gatuno_http::{Http, Reachability, Watch};
use tokio::sync::watch;

use crate::flight::Asked;
use crate::rounds::Backoff;

/// The most images remembered: many times what one screen shows.
///
/// Over it the oldest leave, those
/// that nobody waits for first, and never the one just noted. An image that left stays failed
/// until the screen is built again.
pub const MAX_UNANSWERED: usize = 256;

/// One download, noted before its request is sent.
#[derive(Debug, Clone)]
pub struct Attempt {
    /// The reachability from then on, so a reconnection that comes while the request still runs
    /// is not missed.
    pub reach: Watch<Reachability>,
    /// The changes of network from then on.
    pub network: watch::Receiver<u64>,
}

impl Attempt {
    /// Waits until the image may get an answer: the server answers again, or the network changed
    /// and the server answers on the new one. `false` when the client is gone.
    pub async fn chance(&mut self, http: &Http) -> bool {
        tokio::select! {
            biased;
            back = reconnected(&mut self.reach) => return back,
            // The sender lives as long as the images.
            _ = self.network.changed() => {}
        }
        // The probe of the new network decides. When it misses, the reconnection is the chance.
        !http.confirm_away().await || reconnected(&mut self.reach).await
    }
}

/// Waits until the server answers again; `false` when the client is gone.
async fn reconnected(reach: &mut Watch<Reachability>) -> bool {
    let mut next = reach.changed().await;
    while next == Some(Reachability::Unreachable) {
        next = reach.changed().await;
    }
    next.is_some()
}

/// An attempt that got no answer, as one who waits on it sees it.
#[derive(Debug)]
pub struct Noted {
    /// The attempt.
    pub attempt: Attempt,
    /// The round it was let into, once it was.
    pub round: Option<u64>,
    /// Its failures while the server was there.
    pub own: Backoff,
    /// It changes, once, when someone else asked for the image or when it was forgotten: nothing
    /// is ever sent, but the sender goes with the entry.
    pub replaced: watch::Receiver<()>,
}

#[derive(Debug)]
struct Entry {
    attempt: Attempt,
    round: Option<u64>,
    own: Backoff,
    /// Entries leave oldest first.
    order: u64,
    /// Dropped with the entry, which wakes those who wait on it.
    waiters: watch::Sender<()>,
}

impl Entry {
    fn noted(&self) -> Noted {
        Noted {
            attempt: self.attempt.clone(),
            round: self.round,
            own: self.own,
            replaced: self.waiters.subscribe(),
        }
    }

    /// The lowest leaves first.
    fn worth(&self) -> (bool, u64) {
        (self.waiters.receiver_count() > 0, self.order)
    }
}

#[derive(Debug, Default)]
struct Entries {
    by_image: HashMap<Asked, Entry>,
    noted: u64,
}

impl Entries {
    fn add(&mut self, asked: Asked, (attempt, own): (Attempt, Backoff)) {
        self.noted = self.noted.saturating_add(1);
        let entry = Entry {
            attempt,
            round: None,
            own,
            order: self.noted,
            waiters: watch::Sender::new(()),
        };
        self.by_image.insert(asked, entry);
        shrink(self);
    }
}

fn shrink(Entries { by_image, noted }: &mut Entries) {
    if by_image.len() <= MAX_UNANSWERED {
        return;
    }
    let older = by_image.iter().filter(|(_, entry)| entry.order != *noted);
    let least = older.min_by_key(|(_, entry)| entry.worth());
    if let Some(asked) = least.map(|(asked, _)| asked.clone()) {
        by_image.remove(&asked);
    }
}

/// The attempts that got no answer, by image and session. An image leaves when it is answered,
/// also with a refusal.
#[derive(Debug, Default)]
pub struct Unanswered {
    entries: Mutex<Entries>,
}

impl Unanswered {
    fn entries(&self) -> MutexGuard<'_, Entries> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last attempt for `asked`, when it got no answer.
    #[must_use]
    pub fn last(&self, asked: &Asked) -> Option<Noted> {
        self.entries().by_image.get(asked).map(Entry::noted)
    }

    /// Notes that `attempt` got no answer, and the failures of the image's own.
    pub fn missed(&self, asked: Asked, (attempt, own): (Attempt, Backoff)) {
        self.entries().add(asked, (attempt, own));
    }

    /// Notes that `asked` was let into `round`.
    pub fn entered(&self, asked: &Asked, round: u64) {
        let noted = |entry: &mut Entry| entry.round = Some(round);
        self.entries()
            .by_image
            .entry(asked.clone())
            .and_modify(noted);
    }

    /// Notes that `asked` was answered.
    pub fn answered(&self, asked: &Asked) {
        self.entries().by_image.remove(asked);
    }
}
