//! Adapters layer of the book-details feature: implementations of the ports.

mod changes;
mod library;
mod readings;

pub use crate::adapters::changes::JoinChanges;
pub use crate::adapters::library::ContentLibrary;
pub use crate::adapters::readings::{DownloadStates, StoredReadings};
