//! The clock of the paused runner, re-exported so a test never enables tokio's
//! `test-util` feature itself.

pub use tokio::time::{Instant, advance, sleep, timeout};
