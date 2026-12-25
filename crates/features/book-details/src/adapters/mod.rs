//! Adapters layer of the book-details feature: implementations of the ports.

mod changes;
mod desk;
mod library;
mod readings;

pub use crate::adapters::changes::JoinChanges;
pub use crate::adapters::desk::DownloadDesk;
pub use crate::adapters::library::ContentLibrary;
pub use crate::adapters::readings::StoredReadings;
