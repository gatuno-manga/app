//! Application layer of the account crate: the watched profile and what changes it.
//!
//! That is the fetch that follows the auth state, the upload and the clear. The layer reaches
//! the session, the server, the store and the file system only through the ports of `domain`.

mod account;
mod follow;
mod order;
mod watch;

pub use account::{Account, Ports};
pub use watch::Watch;
