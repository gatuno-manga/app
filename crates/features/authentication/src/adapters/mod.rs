//! Adapters layer of the authentication feature: the port over `http` and `session`, and the
//! pending MFA challenge.

mod challenge;
mod desk;
mod server;
mod wire;

pub use crate::adapters::challenge::Challenge;
pub use crate::adapters::desk::Desk;
pub use crate::adapters::server::ServerEntrance;
