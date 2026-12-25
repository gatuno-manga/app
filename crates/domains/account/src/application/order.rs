//! The order of the answers for the profile (#813). Requests overlap, so the answer that ends
//! last is not always the newest one.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::domain::Profile;

/// A point in the order in which requests start and uploads end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Moment(u64);

/// Gives each moment once, a later one after an earlier one.
#[derive(Debug, Default)]
pub(super) struct Clock(AtomicU64);

impl Clock {
    pub(super) fn now(&self) -> Moment {
        Moment(self.0.fetch_add(1, Ordering::SeqCst))
    }
}

/// Where an answer came from, which says what it may replace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    /// The cached row, for a fetch that could not reach the server. It is no newer than what
    /// shows, so it only fills a gap.
    Cache,
    /// A fetch that started at this moment. The server read the profile some time after it.
    Fetch(Moment),
    /// An upload that just ended. The server may have read the profile for a fetch before it
    /// took the image, unless that fetch starts after this.
    Upload,
}

/// A profile and where it came from.
#[derive(Debug)]
pub(super) struct Answer {
    pub(super) source: Source,
    pub(super) profile: Profile,
}

impl Source {
    /// Whether an answer from here is older than what is known: `newest` is the moment of the
    /// last answer of the server that was taken, and `shown` what shows for the session.
    pub(super) fn is_overtaken(self, newest: Option<Moment>, shown: Option<&Profile>) -> bool {
        match self {
            Self::Cache => shown.is_some(),
            Self::Fetch(started) => Some(started) < newest,
            Self::Upload => false,
        }
    }

    /// The moment to order later answers against, once this one is taken.
    pub(super) fn moment(self, clock: &Clock, newest: Option<Moment>) -> Option<Moment> {
        match self {
            Self::Cache => newest,
            Self::Fetch(started) => Some(started),
            Self::Upload => Some(clock.now()),
        }
    }
}
