//! Adapters of the library crate. Only this layer imports a capability crate.

mod changes;
mod shelf;

pub use crate::adapters::changes::ShelfChanges;
pub use crate::adapters::shelf::DownloadShelf;
