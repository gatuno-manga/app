//! The offline state, Retry, the reload on reconnect and the neighbours of a chapter (#581),
//! over the real `content`, `downloads` and `http` crates and `HttpMock` as the server.
//!
//! "The server is down" is a client whose address nothing listens on; "it comes back" is a
//! mock started on that port. The reconnect event is the reachability of `http` set by the
//! test, so no test waits for a clock.

#![cfg(test)]

#[path = "../session/common.rs"]
pub mod common;
pub mod neighbours;
pub mod states;
