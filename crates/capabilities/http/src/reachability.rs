//! Whether the server answers.
//!
//! The value is reachable until something disproves it. A request to the server that fails to
//! connect flips it at once and a probe of the health endpoint confirms. One that times out or
//! breaks after that, or that a gateway answers, only starts a probe, and the probe decides: one
//! slow endpoint is not a server that is gone, and a value that flipped for it and came back
//! would make its watchers send the slow request again, for ever (#814). While the value is
//! unreachable the probe runs with backoff. A success (of a probe, or of any answered request)
//! starts the stable period, and only a second probe at its end reports "reachable".
//!
//! [`Monitor`] makes every transition at once, on the caller's thread; [`drive`] is the task
//! that sleeps and probes as the current [`Plan`] says.

use std::future::pending;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gatuno_core::ServerAddress;
use tokio::sync::watch;

use crate::constants::{PROBE_BACKOFF, STABLE_PERIOD};
use crate::transport::{Reply, Transport, TransportFailure};
use crate::watch::Watch;

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reachability {
    /// The server answers, or nothing has disproved it yet.
    Reachable,
    /// The server did not answer and has not yet answered for the whole stable period.
    Unreachable,
}

/// What a probe found: the health endpoint answered 2xx, it did not, or a limit of requests
/// refused the probe, which says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Health {
    Passed,
    Missed,
    Throttled,
}

/// What happened.
#[derive(Debug, Clone, Copy)]
enum Event {
    /// A request to the server could not connect.
    Failed,
    /// A request timed out or broke, or a reverse proxy answered 502, 503 or 504: the probe
    /// decides.
    Doubted,
    /// The server answered a request with any other status.
    Answered,
    /// "Network changed", "resumed" or the first base URL.
    Check,
    /// A probe ended.
    Probed(Health),
    /// A test set the value.
    #[cfg(feature = "test-support")]
    Set(Reachability),
}

/// Where the value stands. `step` is the index of the next backoff delay.
#[derive(Debug, Clone, Copy)]
enum Phase {
    Online,
    Down { step: usize },
    Settling { step: usize },
}

impl Phase {
    const fn value(self) -> Reachability {
        match self {
            Self::Online => Reachability::Reachable,
            Self::Down { .. } | Self::Settling { .. } => Reachability::Unreachable,
        }
    }
}

/// The phase and the probe it waits for. `ticket` changes with every transition, so the result
/// of a probe that a later event replaced is ignored.
#[derive(Debug, Clone, Copy)]
struct Plan {
    ticket: u64,
    phase: Phase,
    /// How long until the next probe; `None` when no probe is due.
    probe_after: Option<Duration>,
}

type Next = Option<(Phase, Option<Duration>)>;

impl Plan {
    const fn is_settled(&self) -> bool {
        !matches!((self.phase, self.probe_after), (Phase::Online, Some(_)))
    }

    const fn followed_by(self, phase: Phase, probe_after: Option<Duration>) -> Self {
        Self {
            ticket: self.ticket.wrapping_add(1),
            phase,
            probe_after,
        }
    }
}

/// The next probe after a miss: one backoff step later, the last step repeating.
fn retry(step: usize) -> (Phase, Option<Duration>) {
    let delay = PROBE_BACKOFF.get(step).or_else(|| PROBE_BACKOFF.last());
    let next = step.saturating_add(1);
    (Phase::Down { step: next }, delay.copied())
}

const fn settle(step: usize) -> (Phase, Option<Duration>) {
    (Phase::Settling { step }, Some(STABLE_PERIOD))
}

const ONLINE: (Phase, Option<Duration>) = (Phase::Online, None);
const CHECK_NOW: (Phase, Option<Duration>) = (Phase::Online, Some(Duration::ZERO));
const CONFIRM_NOW: (Phase, Option<Duration>) = (Phase::Down { step: 0 }, Some(Duration::ZERO));

/// The transition `event` causes, `None` when it changes nothing.
fn transition(plan: Plan, event: Event) -> Next {
    match event {
        Event::Failed => on_failure(plan.phase),
        Event::Doubted => on_doubt(plan),
        Event::Answered => on_answer(plan.phase),
        Event::Check => Some(on_check(plan.phase)),
        Event::Probed(health) => Some(on_probe(plan.phase, health)),
        #[cfg(feature = "test-support")]
        Event::Set(Reachability::Reachable) => Some(ONLINE),
        #[cfg(feature = "test-support")]
        Event::Set(Reachability::Unreachable) => Some(retry(0)),
    }
}

fn on_failure(phase: Phase) -> Next {
    match phase {
        Phase::Online => Some(CONFIRM_NOW),
        Phase::Settling { step } => Some(retry(step)),
        Phase::Down { .. } => None,
    }
}

/// A probe already due or running is kept, so a burst of slow requests or gateway errors does not
/// keep restarting it and putting its answer off.
const fn on_doubt(plan: Plan) -> Next {
    match (plan.phase, plan.probe_after) {
        (Phase::Online, None) => Some(CHECK_NOW),
        _ => None,
    }
}

const fn on_answer(phase: Phase) -> Next {
    match phase {
        Phase::Down { step } => Some(settle(step)),
        Phase::Online | Phase::Settling { .. } => None,
    }
}

const fn on_check(phase: Phase) -> (Phase, Option<Duration>) {
    match phase {
        Phase::Online => CHECK_NOW,
        Phase::Down { .. } | Phase::Settling { .. } => CONFIRM_NOW,
    }
}

fn on_probe(phase: Phase, health: Health) -> (Phase, Option<Duration>) {
    match (phase, health) {
        (Phase::Online | Phase::Settling { .. }, Health::Passed)
        | (Phase::Online, Health::Throttled) => ONLINE,
        (Phase::Down { step }, Health::Passed) => settle(step),
        (Phase::Online, Health::Missed) => retry(0),
        (Phase::Down { step } | Phase::Settling { step }, Health::Missed | Health::Throttled) => {
            retry(step)
        }
    }
}

/// What a reply says about the server. A refused certificate says nothing, and neither does a 429:
/// a proxy in front of a server that is away can answer it too (#944).
const fn event_of(reply: &Reply) -> Option<Event> {
    match reply {
        Ok(wire) if matches!(wire.status.as_u16(), 502..=504) => Some(Event::Doubted),
        Ok(wire) if matches!(wire.status.as_u16(), 429) => None,
        Ok(_) | Err(TransportFailure::TooLarge) => Some(Event::Answered),
        Err(TransportFailure::Offline) => Some(Event::Failed),
        Err(TransportFailure::Transient) => Some(Event::Doubted),
        Err(TransportFailure::Tls) => None,
    }
}

/// The value and the plan behind it.
#[derive(Debug)]
pub struct Monitor {
    value: watch::Sender<Reachability>,
    plan: watch::Sender<Plan>,
}

impl Default for Monitor {
    fn default() -> Self {
        Self::new()
    }
}

impl Monitor {
    /// Reachable, with the probe of the start due at once.
    #[must_use]
    pub fn new() -> Self {
        let (phase, probe_after) = CHECK_NOW;
        Self::starting(phase, probe_after)
    }

    /// The start value a test chose, with no probe of the start.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn at(value: Reachability) -> Self {
        let (phase, probe_after) = match value {
            Reachability::Reachable => ONLINE,
            Reachability::Unreachable => retry(0),
        };
        Self::starting(phase, probe_after)
    }

    fn starting(phase: Phase, probe_after: Option<Duration>) -> Self {
        Self {
            value: watch::Sender::new(phase.value()),
            plan: watch::Sender::new(Plan {
                ticket: 0,
                phase,
                probe_after,
            }),
        }
    }

    #[must_use]
    pub fn watch(&self) -> Watch<Reachability> {
        Watch::new(self.value.subscribe())
    }

    /// The value once no probe that could change it from reachable is due or running.
    pub async fn settled(&self) -> Reachability {
        let mut plans = self.plan.subscribe();
        // The sender lives as long as `self`, so the wait ends with a plan.
        let settled = plans.wait_for(Plan::is_settled).await;
        settled.map_or(Reachability::Unreachable, |plan| plan.phase.value())
    }

    /// Takes note of how a request to the server ended.
    pub fn observe(&self, reply: &Reply) {
        self.plan
            .send_if_modified(|plan| self.advance_reply(plan, reply));
    }

    fn advance_reply(&self, plan: &mut Plan, reply: &Reply) -> bool {
        event_of(reply).is_some_and(|event| self.advance(plan, event))
    }

    /// Probe now.
    pub fn check(&self) {
        self.apply(Event::Check);
    }

    #[cfg(feature = "test-support")]
    pub fn set(&self, value: Reachability) {
        self.apply(Event::Set(value));
    }

    fn apply(&self, event: Event) {
        self.plan.send_if_modified(|plan| self.advance(plan, event));
    }

    fn probed(&self, ticket: u64, health: Health) {
        self.plan
            .send_if_modified(|plan| self.advance_probed(plan, (ticket, health)));
    }

    /// The result of a probe that a later event replaced is ignored.
    fn advance_probed(&self, plan: &mut Plan, (ticket, health): (u64, Health)) -> bool {
        plan.ticket == ticket && self.advance(plan, Event::Probed(health))
    }

    /// Runs under the lock of the plan, so the value never disagrees with it.
    fn advance(&self, plan: &mut Plan, event: Event) -> bool {
        transition(*plan, event)
            .inspect(|&next| self.commit(plan, next))
            .is_some()
    }

    fn commit(&self, plan: &mut Plan, (phase, probe_after): (Phase, Option<Duration>)) {
        *plan = plan.followed_by(phase, probe_after);
        self.publish(phase.value());
    }

    fn publish(&self, value: Reachability) {
        self.value
            .send_if_modified(|current| std::mem::replace(current, value) != value);
    }
}

/// What the client and its probe task share: everything a probe needs, and no credential.
/// The probe itself is beside the redirect rule, in `client`.
#[derive(Debug)]
pub struct Link {
    pub base: OnceLock<ServerAddress>,
    pub transport: Transport,
    pub monitor: Monitor,
}

/// The probe task: waits for the due probe and runs it, and starts over when the plan changes.
/// With no probe due, or no server, it only waits for the next plan.
pub async fn drive(link: Arc<Link>) {
    let mut plans = link.monitor.plan.subscribe();
    loop {
        let plan = *plans.borrow_and_update();
        tokio::select! {
            changed = plans.changed() => if changed.is_err() {
                break;
            },
            health = probe_when_due(&link, plan.probe_after) => {
                link.monitor.probed(plan.ticket, health);
            }
        }
    }
}

async fn probe_when_due(link: &Link, probe_after: Option<Duration>) -> Health {
    let (Some(delay), Some(base)) = (probe_after, link.base.get()) else {
        return pending().await;
    };
    tokio::time::sleep(delay).await;
    link.probe(base).await
}
