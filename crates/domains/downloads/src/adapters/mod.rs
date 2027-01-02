//! Adapters of the downloads crate. Only this layer imports a capability crate.

mod catalog;
mod disk;
mod encoding;
mod holdings;
mod ledger;
mod listing;
mod manifests;
mod network;
mod partial;
mod policy;
mod session;
mod signals;
mod sink;
mod store;
mod stored;

pub use crate::adapters::catalog::ContentCatalog;
pub use crate::adapters::disk::DiskFiles;
pub use crate::adapters::ledger::StoredLedger;
pub use crate::adapters::listing::HttpListing;
pub use crate::adapters::manifests::{ContentManifests, sources_of};
pub use crate::adapters::network::HttpNetwork;
pub use crate::adapters::policy::{ContentKinds, DevicePolicy};
pub use crate::adapters::session::{HttpReach, SessionScopes};
pub use crate::adapters::signals::{DeviceSignals, SessionStanding};
pub use crate::adapters::sink::DiskSink;
pub use crate::adapters::store::{MIGRATIONS, StoredRecords};
pub use crate::adapters::stored::ContentStored;
