//! Opening a chapter (#473) over the real `content`, `downloads` and `images` crates: the
//! in-memory store, a temporary directory and `HttpMock` as the server.

#![cfg(test)]

pub mod chapters;
pub mod common;
pub mod pages;
pub mod progress;
pub mod sources;
