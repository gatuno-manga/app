//! When a run starts by itself (`SYNC-C1`, `SYNC-C13`, `SYNC-O2`, #568). [`Schedule`] is the whole
//! rule, over values only: every time is the time passed since the schedule began.

use std::time::Duration;

use crate::domain::Shown;

/// A run starts this long after the last save; each new save starts it again.
pub const SAVE_PAUSE: Duration = Duration::from_secs(10);

/// Reading on without a pause still sends this long after the first save that no run took.
pub const SAVE_LIMIT: Duration = Duration::from_mins(1);

/// Two runs started by a transition into "signed in and reachable" are at least this far apart.
pub const TRANSITION_GAP: Duration = Duration::from_secs(30);

/// A failed run is tried again after this, then after twice as long, and so on.
pub const RETRY_FIRST: Duration = Duration::from_secs(30);

/// The longest of those delays. The wait a 429 asked for can be longer.
pub const RETRY_LIMIT: Duration = Duration::from_mins(5);

/// Whether a run is to start now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    /// Start one.
    Run,
    /// Start none now.
    Wait,
}

/// Whether anything waits to be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waiting {
    /// A row or a read mark does.
    Something,
    /// Nothing does.
    Nothing,
}

/// Whether a run can be made at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    /// The user is signed in and the server answers.
    Ready,
    /// A guest, or the server does not answer.
    #[default]
    Away,
}

/// Whether a run is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Active {
    Run,
    #[default]
    Nothing,
}

/// A run somebody asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    /// What waits is to be sent now: a change of chapter, a close, the background.
    Send,
    /// A chapter was opened: the server is asked for its position, also with nothing to send.
    Opened,
}

/// How a run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// It did all it had to do.
    Done,
    /// It failed, with the wait the server asked for when it asked for one.
    Failed(Option<Duration>),
    /// Its session ended: it says nothing.
    Dropped,
}

/// The saves no run took yet.
#[derive(Debug, Clone, Copy)]
struct Pause {
    first: Duration,
    last: Duration,
}

impl Pause {
    fn due(self) -> Duration {
        let quiet = self.last.saturating_add(SAVE_PAUSE);
        quiet.min(self.first.saturating_add(SAVE_LIMIT))
    }
}

/// What is known of the runs of one session. A new session starts a new one, which is how a
/// sign-out resets every delay.
#[derive(Debug, Default)]
pub struct Schedule {
    link: Link,
    /// A failed run is not tried again while the app is not on the screen.
    app: Shown,
    active: Active,
    /// What was asked for while a run was active, for one that follows it.
    next: Option<Ask>,
    pause: Option<Pause>,
    failures: u32,
    retry: Option<Duration>,
    /// Nothing is sent before this: a 429 said so.
    held: Option<Duration>,
    /// The last run a transition started.
    transition: Option<Duration>,
}

/// The delay before the try that follows `failures` failed runs.
fn backoff(failures: u32) -> Duration {
    let doubled = 1_u32 << failures.saturating_sub(1).min(16);
    RETRY_FIRST.saturating_mul(doubled).min(RETRY_LIMIT)
}

impl Schedule {
    /// A row or a mark was saved.
    pub fn saved(&mut self, now: Duration) {
        let first = self.pause.map_or(now, |pause| pause.first);
        self.pause = Some(Pause { first, last: now });
    }

    /// Somebody asks for a run. While one is active no second one starts: one follows it.
    pub fn ask(&mut self, (now, ask): (Duration, Ask), waiting: impl FnOnce() -> Waiting) -> Start {
        asked(self, (now, ask), waiting)
    }

    /// Whether the user is signed in and the server answers, said at every change of either.
    pub fn reached(&mut self, now: Duration, link: Link) -> Start {
        reached(self, now, link)
    }

    /// Whether the app is on the screen, said at every change. A failed run is not tried again
    /// while it is not; the return to it begins the delays again, and tries at once.
    pub fn shown(&mut self, now: Duration, app: Shown) {
        shown(self, now, app);
    }

    /// Whether a run is active.
    #[must_use]
    pub fn is_running(&self) -> bool {
        self.active == Active::Run
    }

    fn retry_due(&self) -> Option<Duration> {
        self.retry.filter(|_| self.app == Shown::Foreground)
    }

    /// When [`Schedule::fire`] is due; none while nothing waits for a time.
    #[must_use]
    pub fn due(&self) -> Option<Duration> {
        let waits = self.link == Link::Ready && self.active == Active::Nothing;
        let pause = self.pause.map(Pause::due);
        let next = pause.into_iter().chain(self.retry_due()).min();
        let next = next.filter(|_| waits)?;
        Some(self.held.map_or(next, |held| next.max(held)))
    }

    /// The time of [`Schedule::due`] came.
    pub fn fire(&mut self, now: Duration, waiting: impl FnOnce() -> Waiting) -> Start {
        fired(self, now, waiting)
    }

    /// The active run ended.
    pub fn ended(
        &mut self,
        (now, ended): (Duration, Ended),
        waiting: impl FnOnce() -> Waiting,
    ) -> Start {
        self.active = Active::Nothing;
        let next = self.next.take();
        match ended {
            Ended::Done => done(self, (now, next), waiting),
            Ended::Failed(wait) => failed(self, (now, next), wait),
            Ended::Dropped => Start::Wait,
        }
    }
}

fn shown(schedule: &mut Schedule, now: Duration, app: Shown) {
    let was = std::mem::replace(&mut schedule.app, app);
    if was == Shown::Background && app == Shown::Foreground {
        schedule.failures = 0;
        schedule.retry = schedule.retry.map(|_| now);
    }
}

/// Starts the run: it takes every save made so far.
const fn start(schedule: &mut Schedule) -> Start {
    schedule.active = Active::Run;
    schedule.next = None;
    schedule.pause = None;
    schedule.retry = None;
    Start::Run
}

fn is_held(schedule: &Schedule, now: Duration) -> bool {
    schedule.held.is_some_and(|until| now < until)
}

fn asked(
    schedule: &mut Schedule,
    (now, ask): (Duration, Ask),
    waiting: impl FnOnce() -> Waiting,
) -> Start {
    if schedule.link == Link::Away || is_held(schedule, now) {
        return Start::Wait;
    }
    if schedule.active == Active::Run {
        schedule.next = schedule.next.max(Some(ask));
        return Start::Wait;
    }
    match ask {
        Ask::Send if waiting() == Waiting::Nothing => Start::Wait,
        Ask::Send | Ask::Opened => start(schedule),
    }
}

fn reached(schedule: &mut Schedule, now: Duration, link: Link) -> Start {
    let was = std::mem::replace(&mut schedule.link, link);
    let came = was == Link::Away && link == Link::Ready;
    if !came || schedule.active == Active::Run || is_held(schedule, now) {
        return Start::Wait;
    }
    // A save the server's silence held back is not held back by the interval.
    let last = schedule.transition;
    let recent = last.is_some_and(|last| now < last.saturating_add(TRANSITION_GAP));
    if schedule.pause.is_none() && recent {
        return Start::Wait;
    }
    schedule.transition = Some(now);
    start(schedule)
}

fn fired(schedule: &mut Schedule, now: Duration, waiting: impl FnOnce() -> Waiting) -> Start {
    if schedule.due().is_none_or(|due| now < due) {
        return Start::Wait;
    }
    let retried = schedule.retry_due().is_some_and(|due| due <= now);
    if retried || waiting() == Waiting::Something {
        return start(schedule);
    }
    // A run that was active when the save was made took it.
    schedule.pause = None;
    Start::Wait
}

fn done(
    schedule: &mut Schedule,
    (now, next): (Duration, Option<Ask>),
    waiting: impl FnOnce() -> Waiting,
) -> Start {
    schedule.failures = 0;
    schedule.retry = None;
    schedule.held = None;
    next.map_or(Start::Wait, |ask| asked(schedule, (now, ask), waiting))
}

fn failed(
    schedule: &mut Schedule,
    (now, next): (Duration, Option<Ask>),
    wait: Option<Duration>,
) -> Start {
    schedule.failures = schedule.failures.saturating_add(1);
    let delay = backoff(schedule.failures).max(wait.unwrap_or_default());
    schedule.retry = Some(now.saturating_add(delay));
    schedule.held = wait.map(|wait| now.saturating_add(wait));
    // A chapter opened meanwhile still asks for its position: its run does not wait for the
    // retry, only for the wait of a 429.
    let opened = next == Some(Ask::Opened) && wait.is_none();
    if opened && schedule.link == Link::Ready {
        start(schedule)
    } else {
        Start::Wait
    }
}
