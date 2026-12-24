//! Adapters of the downloads crate. Only this layer imports a capability crate.

mod catalog;
mod disk;
mod encoding;
mod store;

pub use crate::adapters::catalog::ContentCatalog;
pub use crate::adapters::disk::DiskFiles;
pub use crate::adapters::store::{MIGRATIONS, StoredRecords};
