//! The book details screen (#449, #464) over the real `content`, `progress` and `downloads` crates:
//! the in-memory store, a temporary directory and `HttpMock` as the server. The tests wait on
//! the state stream, never on the clock: nothing under test sleeps, and `HttpMock` is a real
//! socket, which a paused clock would not suit. `lookup` and `orders` alone run over scripted ports
//! (`fakes`, `desk`), where failures and the order of events are the test's.

#![cfg(test)]

pub mod actions;
pub mod bulk;
pub mod common;
pub mod desk;
pub mod fakes;
pub mod filter;
pub mod heading;
pub mod join;
pub mod languages;
pub mod lookup;
pub mod marks;
pub mod offline;
pub mod orders;
pub mod paging;
pub mod primary;
pub mod selection;
pub mod sensitive;
pub mod session;
