//! The store capability crate: `SQLite` in its own directory and one migration set per crate.
//!
//! A domain or feature crate that owns tables implements [`Migrations`]; `gatuno-ffi` collects
//! the sets and calls [`Database::open`] with the store directory of the config record. The
//! store owns no table. See `docs/architecture/README.md` ("Storage and wipe").

// The modules are public because the crate lints forbid both `pub(crate)` and an unreachable
// `pub`; the crate root re-exports the API.
pub mod database;
pub mod error;
#[cfg(feature = "test-support")]
pub mod fixture;
pub mod foreign_keys;
pub mod migration;
pub mod order;
pub mod read_through;
#[cfg(feature = "test-support")]
pub mod snapshot;

pub use database::{DATABASE_FILE, Database};
pub use error::StoreError;
pub use migration::{Migration, MigrationSet, Migrations, Tier};
pub use order::composition_order;
pub use read_through::{CacheWrite, HasErrorCode, Read, ReadError, Source, read_through};
/// Re-exported so callers query through the version the store links.
pub use rusqlite;

/// The store capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Store {}

impl Store {
    /// Builds the object. It takes no input until the object is wired into `gatuno-ffi`.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}
