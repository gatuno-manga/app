//! What "too many requests" does to the downloads (`DOWN-C22`, #945): what an answer says of the
//! limit of the server, and how long it is left alone.

use std::time::Duration;

use crate::domain::limits::Limits;
use crate::domain::transfer::{FetchFailure, PlanFailure};

/// The shortest wait after a server that names one: a "0" would ask again without end.
const LEAST_NAMED: Duration = Duration::from_secs(1);

/// What an answer says of the limit of requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heard {
    /// The limit is passed; the wait the server named, if it named one.
    TooMany(Option<Duration>),
    /// The request was let through, whatever came of it.
    LetThrough,
    /// Nothing: no answer came.
    Nothing,
}

/// Why a request for a manifest gave no plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unplanned {
    /// "Too many requests", with the wait the server named. It is no failure of the chapter: the
    /// request is made again later and spends no try.
    TooMany(Option<Duration>),
    /// Anything else.
    Failed(PlanFailure),
}

impl From<PlanFailure> for Unplanned {
    fn from(failure: PlanFailure) -> Self {
        Self::Failed(failure)
    }
}

impl Unplanned {
    /// What it says of the limit.
    #[must_use]
    pub const fn heard(self) -> Heard {
        match self {
            Self::TooMany(named) => Heard::TooMany(named),
            Self::Failed(
                PlanFailure::Offline
                | PlanFailure::TimedOut
                | PlanFailure::SessionEnded
                | PlanFailure::Unknown,
            ) => Heard::Nothing,
            Self::Failed(_) => Heard::LetThrough,
        }
    }
}

impl FetchFailure {
    /// What it says of the limit.
    #[must_use]
    pub const fn heard(self) -> Heard {
        match self {
            Self::TooMany(named) => Heard::TooMany(named),
            Self::Offline | Self::TimedOut | Self::SessionEnded | Self::Unknown => Heard::Nothing,
            _ => Heard::LetThrough,
        }
    }
}

impl Limits {
    /// How long nothing is asked for after "too many requests": the wait the server named, or
    /// [`Limits::hold_first`]. One that follows a wait of `before` with nothing let through in
    /// between is at least twice as long. It is never over [`Limits::hold_most`].
    #[must_use]
    pub fn hold(&self, named: Option<Duration>, before: Option<Duration>) -> Duration {
        let asked = named.map_or(self.hold_first, |wait| wait.max(LEAST_NAMED));
        let grown = before.map_or(Duration::ZERO, |last| last.saturating_mul(2));
        asked.max(grown).min(self.hold_most)
    }
}
