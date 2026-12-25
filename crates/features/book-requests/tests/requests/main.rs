//! The book requests (#457) over the real `http`, `session` and `store` crates: `HttpMock` as
//! the server, answering as gatuno-manga/api does at
//! 1bddf0d48a1db8288c8bfcd128ac03ac799d8cee, and the in-memory store.
//!
//! "The server is down" is a client whose address nothing listens on, over the store of an
//! earlier client. An answer that must arrive late is held by the test, so none waits for a
//! clock.

#![cfg(test)]

pub mod common;
pub mod form;
pub mod list;
pub mod main_thread;
pub mod session;
