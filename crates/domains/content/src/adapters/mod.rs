//! Adapters of the content crate. Only this layer imports a capability crate.
//!
//! The server and the cached books are behind the repository port; the migration set is the
//! crate's own.

mod body;
mod cache;
mod chapter_cache;
mod chapter_repository;
mod chapter_rows;
mod chapter_wire;
mod covers;
mod cursor;
mod filter;
mod labels;
mod owner;
mod owner_migration;
mod renditions;
mod repository;
mod request;
mod rows;
mod saved;
mod scan_groups;
#[cfg(test)]
mod scope_fixture;
mod standing;
mod wire;

pub use crate::adapters::cache::MIGRATIONS;
pub use crate::adapters::chapter_repository::ServerChapters;
pub use crate::adapters::covers::StoredCovers;
pub use crate::adapters::labels::ServerLabels;
pub use crate::adapters::repository::ServerBooks;
pub use crate::adapters::saved::{saved_of, saved_text};
pub use crate::adapters::standing::{list_requests, standings};
