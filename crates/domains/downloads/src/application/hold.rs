//! The hold of the whole transfer after "too many requests" (`DOWN-C22`, #945).
//!
//! A limit of the server counts every request of the device, so one that is refused holds all of
//! them: no manifest and no file is asked for until the wait is over. What is in transfer goes on. The
//! requests that are due wait where they are, which spends no try, and no state changes for it: the
//! chapters stay queued or running, so the run and its foreground service live through a wait of a
//! minute at most, and a pause, a delete or a cancel stops them as it stops a transfer.
//!
//! A server that refuses [`Limits::hold_waits`] waits in a row is given up: the whole queue waits for the
//! connection, with the pauses of a host that is away (`pauses.rs`), so the run and its service end.
//! Each later run asks once and ends again, until something is let through.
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

/// Why no request goes out now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Closed {
    /// A wait is on, until then.
    Waits(Instant),
    /// The same, and the server was given up.
    GivenUp(Instant),
}

impl Closed {
    /// When the wait ends.
    pub(super) const fn until(self) -> Instant {
        match self {
            Self::Waits(until) | Self::GivenUp(until) => until,
        }
    }
}

#[derive(Debug, Default)]
struct Waits {
    /// How many there were.
    count: u64,
    /// When the last one ends.
    until: Option<Instant>,
    /// How long it was, when nothing was let through since.
    last: Option<Duration>,
    /// How many there were since something was let through.
    row: u32,
}

impl Waits {
    /// Whether the last wait ended more than `age` ago.
    fn is_past(&self, age: Duration) -> bool {
        self.until.is_some_and(|until| until.elapsed() > age)
    }

    /// What the wait that is on is.
    const fn closed(&self, limits: &Limits) -> fn(Instant) -> Closed {
        match self.row.saturating_sub(limits.hold_waits) {
            0 => Closed::Waits,
            _ => Closed::GivenUp,
        }
    }

    /// Lets go of what is too old to say anything of the limit now. The count of the waits in a row
    /// outlives the longest pause of a server that was given up, or each run after it would sit all of
    /// them out again.
    fn forget(&mut self, limits: &Limits) {
        self.last = self.last.filter(|_| !self.is_past(limits.hold_most));
        let kept = !self.is_past(limits.host_pause_most.saturating_mul(2));
        self.row = self.row.saturating_mul(u32::from(kept));
    }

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
        waits.row = waits.row.saturating_add(1);
        waits.last = Some(wait);
    }
}

const fn let_through(waits: &mut Waits) {
    waits.last = None;
    waits.row = 0;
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

    /// The leave to send a request now, or why there is none.
    pub(super) fn leave(&self) -> Result<Leave, Closed> {
        let waits = self.waits();
        let closed = waits.closed(&self.limits);
        let held = waits.until.filter(|until| *until > Instant::now());
        held.map_or(Ok(Leave(waits.count)), |until| Err(closed(until)))
    }

    /// Until when nothing is asked for, when the server was given up.
    pub(super) fn given_up(&self) -> Option<Instant> {
        match self.leave() {
            Err(Closed::GivenUp(until)) => Some(until),
            _ => None,
        }
    }

    /// Takes in what came of a request that was sent with `leave`.
    pub(super) fn note(&self, leave: Leave, heard: Heard) {
        match heard {
            Heard::TooMany(named) => self.refused(leave, named),
            Heard::LetThrough => let_through(&mut self.waits()),
            Heard::Nothing => (),
        }
    }

    fn refused(&self, leave: Leave, named: Option<Duration>) {
        let mut waits = self.waits();
        waits.forget(&self.limits);
        let wait = self.limits.hold(named, waits.before(leave));
        refuse(&mut waits, leave, wait);
        drop(waits);
        tracing::info!(
            seconds = wait.as_secs(),
            "too many requests: downloads hold"
        );
    }
}

/// Returns when nothing holds, with the leave to send a request; none when the server was given up.
pub(super) async fn leave_of(hold: &Hold) -> Option<Leave> {
    loop {
        match hold.leave() {
            Ok(leave) => return Some(leave),
            Err(Closed::GivenUp(_)) => return None,
            Err(Closed::Waits(until)) => tokio::time::sleep_until(until).await,
        }
    }
}
