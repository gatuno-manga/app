//! Opening a chapter (#473) over the real `content`, `downloads` and `images` crates: the
//! in-memory store, a temporary directory and `HttpMock` as the server.

#![cfg(test)]

pub mod body;
pub mod bursts;
pub mod chapters;
pub mod common;
pub mod image_urls;
pub mod images;
pub mod pages;
pub mod progress;
pub mod raw;
pub mod reporting;
pub mod scan_groups;
pub mod sources;
pub mod text_position;
