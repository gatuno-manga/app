//! The failure count of the benchmarks. One test, because the count is one per process.

use gatuno_testkit::TestkitError;
use gatuno_testkit::bench::{counted, verdict};

/// The failures and the first of them, or `None` for a passing verdict.
fn failed() -> Option<(usize, String)> {
    match verdict() {
        Err(TestkitError::BenchFailed { failures, first }) => Some((failures, first)),
        _ => None,
    }
}

#[test]
fn a_failed_result_fails_the_verdict_and_a_success_does_not() {
    assert_eq!(counted(Ok::<_, &str>(7)), Some(7));
    assert_eq!(failed(), None, "a success is not a failure");

    assert_eq!(counted(Err::<u8, _>("set-up broke")), None);
    assert_eq!(counted(Err::<u8, _>("later")), None);
    assert_eq!(counted(Ok::<_, &str>(8)), Some(8));

    assert_eq!(failed(), Some((2, "\"set-up broke\"".to_owned())));
}
