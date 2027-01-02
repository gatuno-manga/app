//! The home screen (#441) over the real `content`, `progress`, `session` and `http` crates: the
//! in-memory store and `HttpMock` as the server, and the sections as the state shows them.
//!
//! "The server is down" is a client whose address nothing listens on; "it comes back" is a mock
//! started on that port, and the reconnect event is the reachability of `http` set by the test,
//! so no test waits for a clock. The joining of loads is tested over scripted ports in
//! `joining`, where a load can be held.

#![cfg(test)]

pub mod cards;
pub mod closing;
pub mod common;
pub mod continuing;
pub mod joining;
pub mod latest;
pub mod model;
pub mod offline;
pub mod retrying;
pub mod rules;
pub mod scripted;
pub mod sections;
