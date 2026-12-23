//! The live-sync status the reader draws, and the timing rules that move it: the connect
//! timeout and the reconnect backoff (#597).

#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

use std::time::Duration;

use crate::outcome::ConnectOutcome;

/// How long one connect attempt may take before it is ended and counted as a timeout.
///
/// v0.4.1 sets none. It is long enough for a TLS handshake on a slow mobile network, and short
/// enough that three timeouts in a row (48 s with the backoff) say "unreachable" before the
/// user gives up.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

/// The consecutive connect timeouts after which the broker is reported unreachable (#331
/// decision 26).
pub const UNREACHABLE_AFTER_TIMEOUTS: u32 = 3;

/// How long a connection must stay up before a loss of it is retried from the first delay.
///
/// A shorter one carries the backoff on (#700): a broker that accepts and drops at once, for
/// example a duplicate-client-id kick loop, would otherwise be retried every second.
pub const STABLE_AFTER: Duration = Duration::from_secs(30);

/// The wait before the first retry.
pub const BACKOFF_FIRST: Duration = Duration::from_secs(1);

/// Each wait is this many times the one before, up to [`BACKOFF_CAP`].
pub const BACKOFF_FACTOR: u32 = 2;

/// The longest wait between two attempts.
pub const BACKOFF_CAP: Duration = Duration::from_secs(60);

/// The wait before retry number `step`, counted from zero: 1 s, 2 s, 4 s, ... up to the cap.
#[must_use]
pub fn backoff(step: u32) -> Duration {
    let grown = BACKOFF_FIRST.saturating_mul(BACKOFF_FACTOR.saturating_pow(step));
    grown.min(BACKOFF_CAP)
}

/// The live-sync status: the rows "idle" to "rejected" of the table in the design document.
/// A closed set with no text; Kotlin maps each value to a string resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// No connect call yet, or disconnect was called.
    Idle,
    /// An attempt is running, or the crate waits to retry after a lost connection, a network
    /// error or a first or second timeout.
    Connecting,
    /// The broker accepted the connect and the subscriptions.
    Live,
    /// The caller passed "no broker": the api advertises none.
    NoBroker,
    /// An `https` server with the TLS flag off. No attempt is made.
    InsecureBrokerRefused,
    /// The third consecutive connect timeout.
    BrokerUnreachable,
    /// The host refused the connection on the port.
    ConnectionRefused,
    /// The TLS handshake failed.
    TlsFailed,
    /// The broker refused the connect: bad credentials or not authorised.
    Rejected,
}

/// The status an attempt that ended as `outcome` leaves, given the consecutive timeouts
/// counted up to and including it.
pub(super) const fn status_of(outcome: ConnectOutcome, timeouts: u32) -> Status {
    match outcome {
        ConnectOutcome::Connected => Status::Live,
        ConnectOutcome::InsecureBrokerRefused => Status::InsecureBrokerRefused,
        ConnectOutcome::NoBroker => Status::NoBroker,
        ConnectOutcome::TlsFailed => Status::TlsFailed,
        ConnectOutcome::ConnectionRefused => Status::ConnectionRefused,
        ConnectOutcome::Rejected => Status::Rejected,
        ConnectOutcome::TimedOut if timeouts >= UNREACHABLE_AFTER_TIMEOUTS => {
            Status::BrokerUnreachable
        }
        ConnectOutcome::NetworkError | ConnectOutcome::TimedOut => Status::Connecting,
        ConnectOutcome::NoSession | ConnectOutcome::Disconnected => Status::Idle,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{BACKOFF_CAP, backoff};

    #[test]
    fn the_delays_double_up_to_the_cap() {
        let secs: Vec<u64> = (0..9).map(|step| backoff(step).as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
    }

    #[test]
    fn a_huge_step_stays_at_the_cap() {
        assert_eq!(backoff(u32::MAX), BACKOFF_CAP);
        assert!(backoff(0) < Duration::from_secs(2));
    }
}
