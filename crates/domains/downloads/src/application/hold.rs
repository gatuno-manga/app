//! The hold of the whole transfer after "too many requests" (`DOWN-C22`, #945).
//!
//! A limit of the server counts every request of the device, so one that is refused holds all of
//! them: no manifest and no file is asked for until the wait is over. What is in transfer goes on. The
//! requests that are due wait where they are, which spends no try, and no state changes for it: the
//! chapters stay queued or running, so the run and its foreground service live through a wait of a
//! minute at most, and a pause, a delete or a cancel stops them as it stops a transfer.
//!
//! It lives in memory and is of the engine, not of a run: a run that starts in the middle of a wait
//! sits it out, and a new process finds the limit out with its first requests.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

use crate::domain::{Heard, Limits};

/// The leave to send one request, with the wait it came after.
#[derive(Debug, Clone, Copy)]
pub(super) struct Leave(u64);

#[derive(Debug, Default)]
struct Waits {
    /// How many there were.
    count: u64,
    /// When the last one ends.
    until: Option<Instant>,
    /// How long it was, when nothing was let through since.
    last: Option<Duration>,
}

impl Waits {
    /// How long the wait before was, for a refusal of a request with `leave`: none when another one
    /// was refused since, as that one counted it.
    fn before(&self, leave: Leave) -> Option<Duration> {
        self.last.filter(|_| leave.0 == self.count)
    }
}

/// Requests that were on their way together are refused together. The first of them starts a wait, and
/// the others only make it longer when they name more: they say nothing of whether it helped.
fn refuse(waits: &mut Waits, leave: Leave, wait: Duration) {
    waits.until = waits.until.max(Instant::now().checked_add(wait));
    if leave.0 == waits.count {
        waits.count = waits.count.saturating_add(1);
        waits.last = Some(wait);
    }
}

/// Until when nothing is asked for.
#[derive(Debug)]
pub(super) struct Hold {
    limits: Limits,
    waits: Mutex<Waits>,
}

impl Hold {
    pub(super) fn new(limits: Limits) -> Self {
        Self {
            limits,
            waits: Mutex::default(),
        }
    }

    fn waits(&self) -> MutexGuard<'_, Waits> {
        self.waits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The leave to send a request now, or when to ask for one again.
    pub(super) fn leave(&self) -> Result<Leave, Instant> {
        let waits = self.waits();
        let held = waits.until.filter(|until| *until > Instant::now());
        held.map_or(Ok(Leave(waits.count)), Err)
    }

    /// Takes in what came of a request that was sent with `leave`.
    pub(super) fn note(&self, leave: Leave, heard: Heard) {
        match heard {
            Heard::TooMany(named) => self.refused(leave, named),
            Heard::LetThrough => self.waits().last = None,
            Heard::Nothing => (),
        }
    }

    fn refused(&self, leave: Leave, named: Option<Duration>) {
        let mut waits = self.waits();
        let wait = self.limits.hold(named, waits.before(leave));
        refuse(&mut waits, leave, wait);
        drop(waits);
        tracing::info!(
            seconds = wait.as_secs(),
            "too many requests: downloads hold"
        );
    }
}

/// Returns when nothing holds, with the leave to send a request.
pub(super) async fn leave_of(hold: &Hold) -> Leave {
    loop {
        match hold.leave() {
            Ok(leave) => return leave,
            Err(until) => tokio::time::sleep_until(until).await,
        }
    }
}
