//! The one rule for "too many requests" (#944): which answers say it, the wait they name, when a
//! request is sent again and when it gives up.
//!
//! The throttler of the api answers before the route runs, so a refused request did nothing and
//! is safe to repeat whatever its method. A limit counts per route and address, and a passed one
//! refuses everything until its window ends.

use std::slice::Iter;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use gatuno_core::Waiting;
use http::header::{DATE, RETRY_AFTER};
use http::{HeaderMap, HeaderName, HeaderValue};
use serde::Deserialize;
use serde_json::Value;
use tokio::time::Instant;
use url::Url;

use crate::constants::{
    MAX_NAMED_WAIT, THROTTLE_BACKOFF, THROTTLE_BUDGET, THROTTLE_BUDGET_BRIEF, THROTTLE_GAP,
    THROTTLE_PLACES, endpoint,
};

/// Where the wait is. The throttler of the api puts the name of the limit that was passed in the
/// header; a proxy in front of it uses the plain one.
const WAIT_HEADERS: [HeaderName; 4] = [
    RETRY_AFTER,
    HeaderName::from_static("retry-after-short"),
    HeaderName::from_static("retry-after-medium"),
    HeaderName::from_static("retry-after-long"),
];

/// What the message of a throttled GraphQL error holds. The api gives it no code of its own.
const THROTTLED: &str = "ThrottlerException";

/// Routes that keep their own rule, by the end of the path: each send is an attempt the user
/// made, or is counted by a limit of a few per minute that a repeat would use up.
const SENT_ONCE: [&str; 3] = [endpoint::SIGN_IN, endpoint::SIGN_UP, endpoint::AUTH_REFRESH];

/// Whether a throttled request may be sent again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeats {
    /// By the rule of this module (the default).
    WhenThrottled,
    /// Never: the server may have run a part of it, or the caller waits by itself.
    Never,
}

/// Whether requests for `url` keep their own rule.
fn is_sent_once(url: &Url) -> bool {
    let path = url.path().trim_end_matches('/');
    path.contains(endpoint::MFA_PREFIX) || SENT_ONCE.iter().any(|end| path.ends_with(end))
}

/// The longest wait the headers name. A value that is neither seconds nor a date still to come
/// counts as absent, and one over [`MAX_NAMED_WAIT`] as that.
#[must_use]
pub fn wait_named(headers: &HeaderMap) -> Option<Duration> {
    WAIT_HEADERS
        .iter()
        .flat_map(|name| headers.get_all(name))
        .filter_map(|value| wait_in(value, headers))
        .max()
        .map(|wait| wait.min(MAX_NAMED_WAIT))
}

fn wait_in(value: &HeaderValue, headers: &HeaderMap) -> Option<Duration> {
    let text = value.to_str().ok()?.trim();
    seconds_in(text).or_else(|| wait_until(text, headers))
}

/// A number too large for the type is a very long wait, not an absent one.
fn seconds_in(text: &str) -> Option<Duration> {
    let digits = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    digits.then(|| Duration::from_secs(text.parse().unwrap_or(u64::MAX)))
}

/// The time to a date, by the clock of the server when the answer has its `Date`: the clock of
/// the device can be wrong.
fn wait_until(text: &str, headers: &HeaderMap) -> Option<Duration> {
    let end = httpdate::parse_http_date(text).ok()?;
    let now = server_time(headers).unwrap_or_else(SystemTime::now);
    end.duration_since(now).ok()
}

/// The time of the server when it answered: the `Date` of the answer.
#[must_use]
pub fn server_time(headers: &HeaderMap) -> Option<SystemTime> {
    httpdate::parse_http_date(headers.get(DATE)?.to_str().ok()?).ok()
}

#[derive(Debug, Deserialize)]
struct Listed {
    errors: Option<Vec<Value>>,
}

fn names_throttler(error: &Value) -> bool {
    error
        .get("message")
        .and_then(Value::as_str)
        .is_some_and(|message| message.contains(THROTTLED))
}

/// Whether a GraphQL answer of status 200 lists an error of the throttler.
#[must_use]
pub fn is_throttled(body: &[u8]) -> bool {
    serde_json::from_slice(body)
        .ok()
        .and_then(|listed: Listed| listed.errors)
        .is_some_and(|errors| errors.iter().any(names_throttler))
}

/// What is left of the repeats of one request, over its redirects and its retry after a 401.
#[derive(Debug)]
pub struct Patience {
    steps: Iter<'static, Duration>,
    /// The time its waits may still take together.
    budget: Duration,
    /// When the deadline of the request passes.
    ends: Option<Instant>,
}

impl Patience {
    /// The repeats of a request for `url`, sent now.
    #[must_use]
    pub fn new(
        (repeats, waiting): (Repeats, Waiting),
        url: &Url,
        deadline: Option<Duration>,
    ) -> Self {
        let once = repeats == Repeats::Never || is_sent_once(url);
        let steps = THROTTLE_BACKOFF.get(..).filter(|_| !once);
        Self {
            steps: steps.unwrap_or_default().iter(),
            budget: match waiting {
                Waiting::Full => THROTTLE_BUDGET,
                Waiting::Brief => THROTTLE_BUDGET_BRIEF,
            },
            ends: deadline.and_then(|total| Instant::now().checked_add(total)),
        }
    }

    /// The turn at which a throttled request is sent again. `None` when it is given up: no repeat
    /// is left, or the turn is past what is left of the budget or past the deadline.
    pub fn next_turn<'line>(
        &mut self,
        named: Option<Duration>,
        turns: &'line Turns,
    ) -> Option<Turn<'line>> {
        let step = self.steps.next()?;
        let now = Instant::now();
        let turn = turns.take(now.checked_add(named.unwrap_or(*step))?);
        let left = self.budget.checked_sub(turn.moment.duration_since(now))?;
        let in_time = self.ends.is_none_or(|ends| turn.moment < ends);
        self.budget = left;
        in_time.then_some(turn)
    }
}

/// The moments at which the waiting requests are sent, so those refused together do not come back
/// together and pass the limit again.
#[derive(Debug, Default)]
pub struct Turns(Mutex<Vec<Instant>>);

/// The place of one waiting request in the line. Dropping it gives the place back, so a request
/// holds it exactly as long as it waits, however the wait ends.
#[derive(Debug)]
pub struct Turn<'line> {
    line: &'line Turns,
    moment: Instant,
}

impl Turn<'_> {
    /// When the request is sent.
    #[must_use]
    pub const fn moment(&self) -> Instant {
        self.moment
    }
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        let mut taken = self.line.lock();
        let place = taken.iter().position(|other| *other == self.moment);
        let _freed = place.map(|place| taken.swap_remove(place));
        drop(taken);
    }
}

impl Turns {
    fn lock(&self) -> MutexGuard<'_, Vec<Instant>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The first moment from `due` on that no other request has, in steps of [`THROTTLE_GAP`].
    /// With every place taken it is the one fewest have, so the line adds a bounded time.
    fn take(&self, due: Instant) -> Turn<'_> {
        let mut taken = self.lock();
        let moment = (0..THROTTLE_PLACES)
            .filter_map(|place| due.checked_add(THROTTLE_GAP.saturating_mul(place)))
            .min_by_key(|place| crowd_at(&taken, *place))
            .unwrap_or(due);
        taken.push(moment);
        drop(taken);
        Turn { line: self, moment }
    }
}

/// How many of `taken` are less than a gap away from `place`.
fn crowd_at(taken: &[Instant], place: Instant) -> usize {
    taken
        .iter()
        .filter(|other| is_close(**other, place))
        .count()
}

fn is_close(one: Instant, other: Instant) -> bool {
    one.max(other).duration_since(one.min(other)) < THROTTLE_GAP
}
