//! Adapters of the content crate. Only this layer imports a capability crate.
//!
//! The server and the cached books are behind the repository port; the migration set is the
//! crate's own.

mod cache;
mod covers;
mod filter;
mod repository;
mod request;
mod rows;
mod wire;

pub use crate::adapters::cache::MIGRATIONS;
pub use crate::adapters::covers::StoredCovers;
pub use crate::adapters::repository::ServerBooks;
