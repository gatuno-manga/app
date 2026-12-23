//! Adapters of the account crate. Only this layer imports a capability crate.
//!
//! The session is behind the identity port, the profile endpoint and the cached profile row
//! behind the repository port, and the file system behind the file port.

mod cache;
mod files;
mod identity;
mod multipart;
mod repository;
mod wire;

pub use cache::MIGRATIONS;
pub use files::DiskImages;
pub use identity::SessionIdentity;
pub use repository::{ServerProfiles, UPLOAD_RECEIVE_TIMEOUT, UPLOAD_SEND_TIMEOUT};
