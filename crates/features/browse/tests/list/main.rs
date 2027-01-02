//! The books list screen over the real `content` and `preferences` crates (#445, #577, #578): with a fake
//! server behind `content` and the paused-time runner of `testkit`, and in `session` and
//! `device` over the real session, client and in-memory store.

#![cfg(test)]
#![expect(
    clippy::excessive_nesting,
    reason = "the body of a test is an async block, which already is one level"
)]

// Public for the reason the modules of the content tests are: the lints forbid both `pub(crate)`
// and an unreachable `pub`.
pub mod common;
mod device;
mod filters;
mod hidden;
mod launch;
mod layout;
mod offline;
mod options;
mod paging;
mod readings;
mod reload;
pub mod rig;
mod scope;
mod search;
mod session;
mod sort;
mod wire;
