//! The contract with the api (#989): the crates of the app make each call they can make against a
//! real one, with no mock, and read the answer.
//!
//! `just contract-test` starts the api in containers of its own and runs this; without it every
//! test is ignored. A failed test names the call that differs. The tests run one after the other
//! and share one signed-in app, as the limits of the api count by address.

#![cfg(test)]

// Public because the lints forbid both `pub(crate)` and an unreachable `pub`.
pub mod app;

mod account;
mod downloads;
mod library;
mod live;
mod progress;
mod reader;
mod sign_out;
mod throttled;
