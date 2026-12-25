//! The books list screen over the real `content` and `preferences` crates, with a fake server
//! behind `content` and the paused-time runner of `testkit` (#445).

#![cfg(test)]
#![expect(
    clippy::excessive_nesting,
    reason = "the body of a test is an async block, which already is one level"
)]

// Public for the reason the modules of the content tests are: the lints forbid both `pub(crate)`
// and an unreachable `pub`.
pub mod common;
mod paging;
mod reload;
mod search;
mod sort;
