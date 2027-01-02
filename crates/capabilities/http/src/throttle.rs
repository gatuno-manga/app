//! The one rule for "too many requests" (#944): which answers say it, the wait they name, when a
//! request is sent again and when it gives up.
//!
//! The throttler of the api answers before the route runs, so a refused request did nothing and
//! is safe to repeat whatever its method. A limit counts per route and address, and a passed one
//! refuses everything until its window ends.

use std::slice::Iter;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use http::header::{DATE, RETRY_AFTER};
use http::{HeaderMap, HeaderName, HeaderValue};
use serde::Deserialize;
use serde_json::Value;
use tokio::time::Instant;
use url::Url;

use crate::constants::{
    MAX_THROTTLE_WAIT, THROTTLE_BACKOFF, THROTTLE_GAP, THROTTLE_PLACES, endpoint,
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
    /// Never: the server may have run a part of it.
    Never,
}

/// Whether requests for `url` keep their own rule.
fn is_sent_once(url: &Url) -> bool {
    let path = url.path().trim_end_matches('/');
    path.contains(endpoint::MFA_PREFIX) || SENT_ONCE.iter().any(|end| path.ends_with(end))
}

/// The longest wait the headers name. A value that is neither seconds nor a date still to come
/// counts as absent.
#[must_use]
pub fn wait_named(headers: &HeaderMap) -> Option<Duration> {
    WAIT_HEADERS
        .iter()
        .flat_map(|name| headers.get_all(name))
        .filter_map(|value| wait_in(value, headers))
        .max()
}

fn wait_in(value: &HeaderValue, headers: &HeaderMap) -> Option<Duration> {
    let text = value.to_str().ok()?.trim();
    text.parse()
        .map(Duration::from_secs)
        .ok()
        .or_else(|| wait_until(text, headers))
}

/// The time to a date, by the clock of the server when the answer has its `Date`: the clock of
/// the device can be wrong.
fn wait_until(text: &str, headers: &HeaderMap) -> Option<Duration> {
    let end = httpdate::parse_http_date(text).ok()?;
    let now = headers
        .get(DATE)
        .and_then(|value| httpdate::parse_http_date(value.to_str().ok()?).ok())
        .unwrap_or_else(SystemTime::now);
    end.duration_since(now).ok()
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
    /// When the deadline of the request passes.
    ends: Option<Instant>,
}

impl Patience {
    /// The repeats of a request for `url`, sent now.
    #[must_use]
    pub fn new(repeats: Repeats, url: &Url, deadline: Option<Duration>) -> Self {
        let once = repeats == Repeats::Never || is_sent_once(url);
        let steps = THROTTLE_BACKOFF.get(..).filter(|_| !once);
        Self {
            steps: steps.unwrap_or_default().iter(),
            ends: deadline.and_then(|total| Instant::now().checked_add(total)),
        }
    }

    /// When a throttled request is sent again. `None` when it is given up: no repeat is left, the
    /// wait is too long, or it would end after the deadline.
    pub fn next_turn(&mut self, named: Option<Duration>, turns: &Turns) -> Option<Instant> {
        let step = self.steps.next()?;
        let wait = Some(named.unwrap_or(*step)).filter(|wait| *wait <= MAX_THROTTLE_WAIT)?;
        let turn = turns.take(Instant::now().checked_add(wait)?);
        self.ends.is_none_or(|ends| turn < ends).then_some(turn)
    }
}

/// The moments at which the waiting requests are sent, so those refused together do not come back
/// together and pass the limit again.
#[derive(Debug, Default)]
pub struct Turns(Mutex<Vec<Instant>>);

impl Turns {
    /// The first moment from `due` on that no other request has, in steps of [`THROTTLE_GAP`].
    /// With every place taken it is the one fewest have, so the line adds a bounded time.
    fn take(&self, due: Instant) -> Instant {
        let now = Instant::now();
        let mut taken = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        taken.retain(|turn| *turn >= now);
        let turn = (0..THROTTLE_PLACES)
            .filter_map(|place| due.checked_add(THROTTLE_GAP.saturating_mul(place)))
            .min_by_key(|place| taken.iter().filter(|turn| is_close(**turn, *place)).count())
            .unwrap_or(due);
        taken.push(turn);
        drop(taken);
        turn
    }
}

fn is_close(one: Instant, other: Instant) -> bool {
    one.max(other).duration_since(one.min(other)) < THROTTLE_GAP
}
