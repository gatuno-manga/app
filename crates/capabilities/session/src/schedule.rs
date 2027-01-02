//! The scheduled refresh (`AUTH-C13`, `AUTH-C14`, `AUTH-C20`): one task per session, woken by
//! its timer or by a change of the tokens or of an entry. Every refresh it starts goes through
//! [`Session::refresh`]. It is also the refresh at startup (`AUTH-C12`): the first plan of a
//! token restored already expired is due at once.

use std::sync::{Arc, Weak};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::time::{Instant, timeout_at};

use crate::refresh::RefreshError;
use crate::session::{Session, State};
use crate::token::Token;

/// How long before the expiry the token is refreshed, in seconds. A token this near its end is
/// also the one a 403 is not believed for ([`Session::is_at_its_end`]).
const LEAD_SECS: u64 = 60;
/// The wait after the first failed refresh. It doubles with each further failure.
const FIRST_BACKOFF: Duration = Duration::from_secs(30);
/// The longest wait between two tries.
const MAX_BACKOFF: Duration = Duration::from_mins(5);
/// The least time between a refresh and the next one the timer starts, so a token that is
/// born within [`LEAD_SECS`] of its expiry (a device clock ahead of the server) cannot loop.
const FLOOR: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Running,
    Paused,
}

/// What the task is told. It compares the value with the one it saw last.
#[derive(Debug, Clone, Copy, Default)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and this type is not exported"
)]
pub(crate) struct Events {
    tokens: u64,
    resumes: u64,
    reachable: u64,
    mode: Mode,
}

impl Events {
    pub(super) const fn tokens_changed(&mut self) {
        self.tokens = self.tokens.wrapping_add(1);
    }

    const fn reachable_again(&mut self) {
        self.reachable = self.reachable.wrapping_add(1);
    }

    fn pause(&mut self) -> bool {
        let changed = self.mode == Mode::Running;
        self.mode = Mode::Paused;
        changed
    }

    fn resume(&mut self) -> bool {
        let changed = self.mode == Mode::Paused;
        self.mode = Mode::Running;
        self.resumes = self.resumes.wrapping_add(u64::from(changed));
        changed
    }
}

/// Why the task woke.
enum Wake {
    Due,
    Told(Events),
    Gone,
}

async fn told(events: &mut watch::Receiver<Events>) -> Wake {
    match events.changed().await {
        Ok(()) => Wake::Told(*events.borrow_and_update()),
        Err(_) => Wake::Gone,
    }
}

async fn wait(events: &mut watch::Receiver<Events>, due: Option<Instant>) -> Wake {
    match due {
        Some(deadline) => timeout_at(deadline, told(events))
            .await
            .unwrap_or(Wake::Due),
        None => told(events).await,
    }
}

/// What the task remembers between two wakes.
#[derive(Debug)]
struct Schedule {
    seen: Events,
    due: Option<Instant>,
    backoff: Duration,
    last_start: Option<Instant>,
}

impl Schedule {
    const fn new(seen: Events) -> Self {
        Self {
            seen,
            due: None,
            backoff: FIRST_BACKOFF,
            last_start: None,
        }
    }

    /// Sets the timer from the expiry of the tokens. No timer while paused, signed out,
    /// refused, or for a token without an expiry.
    fn plan(&mut self, session: &Session) {
        let left = session
            .seconds_left()
            .filter(|_| self.seen.mode == Mode::Running);
        let floor = self
            .last_start
            .map_or(Duration::ZERO, |last| FLOOR.saturating_sub(last.elapsed()));
        self.due = left.and_then(|left| deadline(left, floor));
    }

    /// Takes what was told, and says whether to refresh now.
    fn react(&mut self, session: &Session, events: Events) -> bool {
        let before = std::mem::replace(&mut self.seen, events);
        let resumed = before.resumes != events.resumes;
        let replan = events.mode == Mode::Paused || resumed || before.tokens != events.tokens;
        replan.then(|| self.replan(session));
        // Resume and reachable-again refresh at once, the floor aside.
        let near = resumed && events.mode == Mode::Running && within(session, LEAD_SECS);
        let back = before.reachable != events.reachable && within(session, 0);
        near || back
    }

    fn replan(&mut self, session: &Session) {
        self.backoff = FIRST_BACKOFF;
        self.plan(session);
    }

    async fn attempt(&mut self, session: &Session) {
        self.last_start = Some(Instant::now());
        let tokens = self.seen.tokens;
        // Never raced against a signal: a dropped refresh could lose rotated tokens.
        match session.refresh().await {
            Err(RefreshError::Transient) => self.retry(),
            Err(RefreshError::Store(_)) => self.retry_unsaved(tokens),
            // New tokens are planned when their change arrives; an ended session has no timer.
            // A refused certificate has no timer either: resume, "reachable again" or a changed
            // token plans the next try, and a 401 on a request refreshes at once.
            Ok(()) => self.due = None,
            Err(ended @ (RefreshError::SessionEnded | RefreshError::SignedOut)) => self.stop(ended),
            Err(untrusted @ RefreshError::Untrusted) => self.stop(untrusted),
        }
    }

    /// No timer follows `_why`: something else plans the next try.
    const fn stop(&mut self, _why: RefreshError) {
        self.due = None;
    }

    /// The new tokens are only in memory. Their own change must not cancel the wait.
    fn retry_unsaved(&mut self, tokens_before: u64) {
        self.seen.tokens = tokens_before.wrapping_add(1);
        self.retry();
    }

    fn retry(&mut self) {
        let running = self.seen.mode == Mode::Running;
        self.due = Instant::now().checked_add(self.backoff).filter(|_| running);
        self.backoff = self.backoff.saturating_mul(2).min(MAX_BACKOFF);
    }
}

/// When to refresh a token that expires in `left` seconds, no sooner than `floor` from now.
fn deadline(left: u64, floor: Duration) -> Option<Instant> {
    let lead = Duration::from_secs(left.saturating_sub(LEAD_SECS));
    Instant::now().checked_add(lead.max(floor))
}

/// Whether the usable token expires within `secs`.
fn within(session: &Session, secs: u64) -> bool {
    session.seconds_left().is_some_and(|left| left <= secs)
}

async fn step(schedule: &mut Schedule, session: &Session, wake: Wake) {
    let now = match wake {
        // A refusal of a refresh somebody else started sends no change, so look again.
        Wake::Due => schedule.due.take().is_some() && session.seconds_left().is_some(),
        Wake::Told(events) => schedule.react(session, events),
        Wake::Gone => false,
    };
    if now {
        schedule.attempt(session).await;
    }
}

/// Runs until the session is dropped. It holds the session only while it works.
async fn run(state: Weak<State>, mut events: watch::Receiver<Events>) {
    let mut schedule = Schedule::new(Events::default());
    // Planned first, so what was told before the task first ran is handled like any change.
    if let Some(session) = state.upgrade().map(Session::over) {
        schedule.plan(&session);
    }
    let mut wake = Wake::Told(*events.borrow_and_update());
    // Dropping the session closes the channel, which ends the wait; the upgrade then fails.
    while let Some(session) = state.upgrade().map(Session::over) {
        step(&mut schedule, &session, wake).await;
        drop(session);
        wake = wait(&mut events, schedule.due).await;
    }
}

impl Session {
    pub(super) fn start_schedule(&self, runtime: &Handle) {
        let state = Arc::downgrade(self.state());
        runtime.spawn(run(state, self.state().events.subscribe()));
    }

    /// Whether `token` has expired or expires within 1 minute, at `server_now` (seconds since the
    /// Unix epoch) when the server told its time, else by the clock of the device. `false` for a
    /// token that does not say when it expires.
    #[must_use]
    pub fn is_at_its_end(&self, token: &Token, server_now: Option<u64>) -> bool {
        let now = server_now.unwrap_or_else(|| self.state().clock.now_secs());
        token
            .claims()
            .and_then(|(_, expires_at)| expires_at)
            .is_some_and(|end| end.saturating_sub(now) <= LEAD_SECS)
    }

    /// Stops the scheduled refresh, for an app that goes to the background. A refresh already
    /// in flight completes. Safe to call at any time and twice in a row.
    pub fn pause_refresh(&self) {
        self.state().events.send_if_modified(Events::pause);
    }

    /// Restarts the scheduled refresh after [`Session::pause_refresh`]. A token that is expired
    /// or within 1 minute of its expiry is refreshed at once. Safe to call at any time and
    /// twice in a row.
    pub fn resume_refresh(&self) {
        self.state().events.send_if_modified(Events::resume);
    }

    /// The server answers again: an expired token is refreshed at once, also while paused.
    /// Nothing happens for a token that has not expired. Safe to call at any time.
    pub fn server_reachable_again(&self) {
        self.state().events.send_modify(Events::reachable_again);
    }
}
