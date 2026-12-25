//! The pauses between requests for images that got no answer (#878).
//!
//! A round is what one reconnection, or one change of network, lets be asked for again. On an
//! overloaded server the requests of a round can make the health check miss too, so that the
//! round itself brings the next reconnection. A pause that grows with each such round keeps that
//! from going on at full speed. An image that gets no answer from a server that is there has a
//! pause of its own, and puts no other image off.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_core::RequestScope;
use gatuno_http::{Reachability, Watch};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until};

/// How long after the last failure the next try starts, by how many failed in a row; the last
/// pause repeats. The first try has none.
pub const ROUND_PAUSES: [Duration; 6] = [
    Duration::from_secs(10),
    Duration::from_secs(20),
    Duration::from_secs(40),
    Duration::from_secs(80),
    Duration::from_secs(160),
    Duration::from_secs(300),
];

/// With no failure for this long, the ones before are forgotten. It is longer than every pause,
/// so that a server that keeps coming and going is not forgiven by its own pause.
pub const FORGOTTEN_AFTER: Duration = Duration::from_secs(600);

/// Failures in a row and the pause they bring. The clock stops while the device is in deep sleep.
#[derive(Debug, Clone, Copy, Default)]
pub struct Backoff {
    in_a_row: usize,
    last: Option<Instant>,
}

impl Backoff {
    /// Whether nothing failed.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        self.in_a_row == 0
    }

    /// One more failure, now.
    #[must_use]
    pub fn failed(self, now: Instant) -> Self {
        let recent = self
            .last
            .filter(|last| now.saturating_duration_since(*last) < FORGOTTEN_AFTER);
        let before = recent.map_or(0, |_| self.in_a_row);
        Self {
            in_a_row: before.saturating_add(1),
            last: Some(now),
        }
    }

    /// When the next try may start; `None` for at once.
    fn next_start(&self) -> Option<Instant> {
        let step = self.in_a_row.checked_sub(1)?;
        let pause = ROUND_PAUSES.get(step).or_else(|| ROUND_PAUSES.last())?;
        self.last?.checked_add(*pause)
    }

    /// Waits until the next try may start.
    pub async fn pause(self) {
        wait_until(self.next_start()).await;
    }
}

async fn wait_until(start: Option<Instant>) {
    if let Some(start) = start {
        sleep_until(start).await;
    }
}

#[derive(Debug)]
struct State {
    /// What opens a round: each has changed since the last look when there was a new reason.
    reach: Watch<Reachability>,
    network: watch::Receiver<u64>,
    /// The session of the rounds; those of the one before count for nothing.
    scope: Option<RequestScope>,
    /// The first round of the session.
    first: u64,
    /// The round open now, from 1.
    round: u64,
    /// The newest round that failed; 0 for none.
    failed: u64,
    /// The newest round with an answer; 0 for none.
    answered: u64,
    backoff: Backoff,
}

impl State {
    /// Whether the open round had answers and did not fail.
    const fn succeeded(&self) -> bool {
        self.answered == self.round && self.failed < self.round
    }

    /// When the next round of the session `scope` may start; `None` for at once.
    fn next_start(&self, scope: &RequestScope) -> Option<Instant> {
        let counts = self.scope.as_ref() == Some(scope) && !self.succeeded();
        counts.then_some(self.backoff)?.next_start()
    }

    /// Whether there was a new reason to ask again since the last look.
    fn has_new_reason(&mut self) -> bool {
        let moved = self.network.has_changed().unwrap_or(false);
        self.network.mark_unchanged();
        self.reach.take_change().is_some() || moved
    }

    const fn next_round(&mut self) {
        self.round = self.round.saturating_add(1);
    }
}

fn open(state: &mut State) {
    if state.succeeded() {
        state.backoff = Backoff::default();
    }
    state.next_round();
}

/// The failures of one round count once, but each puts the next round off.
fn fail(state: &mut State, round: u64, now: Instant) {
    if round < state.first {
        return;
    }
    if round > state.failed {
        state.failed = round;
        state.backoff = state.backoff.failed(now);
    }
    state.backoff.last = Some(now);
}

/// Opens a round when there is a new reason to, or a new session, and answers the one open.
fn round_now(state: &mut State, scope: &RequestScope) -> u64 {
    let has_reason = state.has_new_reason();
    if state.scope.as_ref() != Some(scope) {
        state.next_round();
        state.first = state.round;
        state.scope = Some(scope.clone());
        state.backoff = Backoff::default();
    } else if has_reason {
        open(state);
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
                scope: None,
                first: 1,
                round: 1,
                failed: 0,
                answered: 0,
                backoff: Backoff {
                    in_a_row: 0,
                    last: None,
                },
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn next_start(&self, scope: &RequestScope) -> Option<Instant> {
        let start = self.state().next_start(scope);
        start.filter(|start| *start > Instant::now())
    }

    /// Waits until the next round of the session `scope` may start. A failure that comes
    /// meanwhile puts it off.
    pub async fn pause(&self, scope: &RequestScope) {
        paused(self, scope).await;
    }

    /// Lets one image into the open round, which is a new one after a new reason to ask again.
    /// It answers the round, for [`Rounds::answered`] and [`Rounds::failed`].
    pub fn enter(&self, scope: &RequestScope) -> u64 {
        round_now(&mut self.state(), scope)
    }

    /// An image let into `round` was answered.
    pub fn answered(&self, round: u64) {
        let mut state = self.state();
        state.answered = state.answered.max(round);
    }

    /// An image let into `round` got no answer, and the server went away.
    pub fn failed(&self, round: u64) {
        fail(&mut self.state(), round, Instant::now());
    }
}

async fn paused(rounds: &Rounds, scope: &RequestScope) {
    while let Some(start) = rounds.next_start(scope) {
        sleep_until(start).await;
    }
}
