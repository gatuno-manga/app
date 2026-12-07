//! The paused runner completes long timers at once and advances by exact amounts.

use std::time::Duration;

use gatuno_testkit::block_on_paused;
use gatuno_testkit::time::{Instant, advance, sleep};

#[test]
fn a_sleep_of_one_hour_completes_without_waiting() {
    let started = std::time::Instant::now();
    let slept = block_on_paused(async {
        let before = Instant::now();
        sleep(Duration::from_secs(3600)).await;
        before.elapsed()
    });
    assert!(matches!(slept, Ok(elapsed) if elapsed >= Duration::from_secs(3600)));
    assert!(started.elapsed() < Duration::from_secs(60));
}

#[test]
fn an_exact_advance_fires_one_of_two_timers() {
    let fired = block_on_paused(async {
        let short = tokio::spawn(sleep(Duration::from_secs(10)));
        let long = tokio::spawn(sleep(Duration::from_secs(20)));
        advance(Duration::from_secs(10)).await;
        tokio::task::yield_now().await;
        (short.is_finished(), long.is_finished())
    });
    assert!(matches!(fired, Ok((true, false))));
}
