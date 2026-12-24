//! Adapters of the downloads crate. Only this layer imports a capability crate.

mod catalog;
mod disk;
mod encoding;
mod manifests;
mod network;
mod policy;
mod session;
mod sink;
mod store;
mod stored;

pub use crate::adapters::catalog::ContentCatalog;
pub use crate::adapters::disk::DiskFiles;
pub use crate::adapters::manifests::{ContentManifests, sources_of};
pub use crate::adapters::network::HttpNetwork;
pub use crate::adapters::policy::{ContentKinds, DevicePolicy};
pub use crate::adapters::session::{HttpReach, SessionScopes};
pub use crate::adapters::sink::DiskSink;
pub use crate::adapters::store::{MIGRATIONS, StoredRecords};
pub use crate::adapters::stored::ContentStored;
