//! The limits of the file transfer (`DOWN-C12`). They are values so that a test can shrink them;
//! `Limits::default()` is the rule.

use std::time::Duration;

use crate::domain::file::ByteCount;

/// The free space a download keeps (`DOWN-C12`): 200 MB.
pub const MIN_FREE: ByteCount = ByteCount::new(200 * 1024 * 1024);

/// How the engine paces its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Chapters running at once: at most 4 by default, each planned and then transferred one
    /// file at a time. A chapter past the cap waits as queued. This is a rule of v1, not of
    /// v0.4.1 (`DOWN-C12`).
    pub running: usize,
    /// Manifests fetched at once (`DOWN-C12`: 4).
    pub planning: usize,
    /// How many times a manifest is tried again after a timeout or a 502, 503 or 504
    /// (`DOWN-C12`: 3), so it has one try more than that. A 429 is no try ([`Limits::hold`]).
    pub manifest_retries: u32,
    /// How long the server has to answer a manifest request (`DOWN-C12`: 30 s).
    pub manifest_receive: Duration,
    /// The tries a file gets, the first included (`DOWN-C12`: 3).
    pub file_tries: u32,
    /// How long the server may stay silent in the middle of a file before the try fails. A file
    /// has no limit on its whole time (`DOWN-G2`).
    pub file_receive: Duration,
    /// The wait before a try that follows a failed one.
    pub retry_delay: Duration,
    /// How long nothing is asked for after "too many requests" that names no wait (`DOWN-C22`:
    /// 10 s).
    pub hold_first: Duration,
    /// The longest of those waits, whatever the server names (`DOWN-C22`: 60 s).
    pub hold_most: Duration,
    /// How many of those waits in a row, with nothing let through, a run sits out (`DOWN-C22`: 10, which
    /// is about 8 minutes). At the next refusal the queue waits as for a host that is away
    /// ([`Limits::host_pause`]).
    pub hold_waits: u32,
    /// The pause of a chapter whose files are on a host that cannot be reached while the server
    /// answers (#864); it doubles each time in a row, up to [`Limits::host_pause_most`].
    pub host_pause_first: Duration,
    /// The longest of those pauses.
    pub host_pause_most: Duration,
    /// The free space that must remain after a file (`DOWN-C12`: 200 MB).
    pub min_free: ByteCount,
}

impl Limits {
    /// The pause after a host could not be reached, when that had happened `before` times in a row.
    #[must_use]
    pub fn host_pause(&self, before: u32) -> Duration {
        let times = 2_u32.saturating_pow(before);
        let pause = self.host_pause_first.saturating_mul(times);
        pause.min(self.host_pause_most)
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            running: 4,
            planning: 4,
            manifest_retries: 3,
            manifest_receive: Duration::from_secs(30),
            file_tries: 3,
            file_receive: Duration::from_secs(30),
            retry_delay: Duration::from_secs(2),
            hold_first: Duration::from_secs(10),
            hold_most: Duration::from_mins(1),
            hold_waits: 10,
            host_pause_first: Duration::from_secs(30),
            host_pause_most: Duration::from_hours(1),
            min_free: MIN_FREE,
        }
    }
}
