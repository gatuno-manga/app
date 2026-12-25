//! The pause between rounds of images asked for again (#878).
//!
//! A round is what one reconnection, or one change of network, lets be asked for again. On an
//! overloaded server the requests of a round can make the health check miss too, so that the
//! round itself brings the next reconnection. The pause that grows with each round that failed
//! keeps that from going on at full speed.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_http::{Reachability, Watch};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

/// How long after the last failure of a round the next one starts, by how many rounds failed
/// in a row; the last pause repeats. The first round has none.
pub const ROUND_PAUSES: [Duration; 6] = [
    Duration::from_secs(10),
    Duration::from_secs(20),
    Duration::from_secs(40),
    Duration::from_secs(80),
    Duration::from_secs(160),
    Duration::from_secs(300),
];

/// With no failure for this long, the rounds that failed before are forgotten. It is longer than
/// every pause, so that a server that keeps coming and going is not forgiven by its own pause.
pub const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

#[derive(Debug)]
struct State {
    /// What opens a round: each has changed since the last look when there was a new reason.
    reach: Watch<Reachability>,
    network: watch::Receiver<u64>,
    /// The round open now, from 1.
    round: u64,
    /// The newest round that failed; 0 for none.
    failed: u64,
    /// The newest round with an answer; 0 for none.
    answered: u64,
    /// How many rounds failed in a row.
    in_a_row: usize,
    last_failure: Option<Instant>,
}

impl State {
    /// Whether the open round had answers and nothing else.
    const fn succeeded(&self) -> bool {
        self.answered == self.round && self.failed < self.round
    }

    fn is_old(&self, now: Instant) -> bool {
        self.last_failure
            .is_some_and(|last| now.saturating_duration_since(last) >= FORGOTTEN_AFTER)
    }

    /// When the next round may start; `None` for at once.
    fn next_start(&self) -> Option<Instant> {
        let failed = (!self.succeeded()).then_some(self.in_a_row)?;
        let step = failed.checked_sub(1)?;
        let pause = ROUND_PAUSES.get(step).or_else(|| ROUND_PAUSES.last())?;
        self.last_failure?.checked_add(*pause)
    }

    /// Whether there was a new reason to ask again since the last look.
    fn has_new_reason(&mut self) -> bool {
        let moved = self.network.has_changed().unwrap_or(false);
        self.network.mark_unchanged();
        self.reach.take_change().is_some() || moved
    }
}

fn open(state: &mut State, now: Instant) {
    if state.succeeded() || state.is_old(now) {
        state.in_a_row = 0;
    }
    state.round = state.round.saturating_add(1);
}

/// One failure is enough for a round to have failed, and more count once.
const fn fail(state: &mut State, round: Option<u64>, now: Instant) {
    let Some(round) = round else {
        return;
    };
    state.last_failure = Some(now);
    if round > state.failed {
        state.failed = round;
        state.in_a_row = state.in_a_row.saturating_add(1);
    }
}

/// Opens a round when there is a new reason to, and answers the one open.
fn round_now(state: &mut State, now: Instant) -> u64 {
    if state.has_new_reason() {
        open(state, now);
    }
    state.round
}

/// The rounds of one kind of image, and how they ended.
#[derive(Debug)]
pub struct Rounds {
    state: Mutex<State>,
}

impl Rounds {
    /// No round yet. `reach` and `network` are what opens one.
    #[must_use]
    pub const fn new(reach: Watch<Reachability>, network: watch::Receiver<u64>) -> Self {
        Self {
            state: Mutex::new(State {
                reach,
                network,
                round: 1,
                failed: 0,
                answered: 0,
                in_a_row: 0,
                last_failure: None,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next_start(&self) -> Option<Instant> {
        let start = self.state().next_start();
        start.filter(|start| *start > Instant::now())
    }

    /// Waits until the next round may start. A failure that comes meanwhile puts it off.
    pub async fn pause(&self) {
        paused(self).await;
    }

    /// Lets one image into the open round, which is a new one after a new reason to ask again.
    /// It answers the round, for [`Rounds::answered`] and [`Rounds::failed`].
    pub fn enter(&self) -> u64 {
        round_now(&mut self.state(), Instant::now())
    }

    /// An image was answered. `round` is the one it was let into, if any: a request that no
    /// round let through says nothing about one.
    pub fn answered(&self, round: Option<u64>) {
        let mut state = self.state();
        state.answered = state.answered.max(round.unwrap_or(0));
    }

    /// An image got no answer. `round` is as for [`Rounds::answered`].
    pub fn failed(&self, round: Option<u64>) {
        fail(&mut self.state(), round, Instant::now());
    }
}

async fn paused(rounds: &Rounds) {
    while let Some(start) = rounds.next_start() {
        sleep_until(start).await;
    }
}
