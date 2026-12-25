//! The book details screen (#449) over the real `content`, `progress` and `downloads` crates:
//! the in-memory store, a temporary directory and `HttpMock` as the server. The tests wait on
//! the state stream, never on the clock: nothing under test sleeps, and `HttpMock` is a real
//! socket, which a paused clock would not suit.

#![cfg(test)]

pub mod common;
pub mod join;
pub mod offline;
pub mod paging;
pub mod primary;
pub mod session;
