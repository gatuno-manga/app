//! Adapters layer of the authentication feature: the ports over `http` and `session`,
//! and the pending MFA challenge.

mod challenge;
mod desk;
mod factor_wire;
mod limits;
mod server;
mod verify;
mod visit;
mod wire;

pub use crate::adapters::challenge::Challenge;
pub use crate::adapters::desk::Desk;
pub use crate::adapters::server::ServerEntrance;
pub use crate::adapters::verify::ServerChallenges;
pub use crate::adapters::visit::SessionVisitors;
