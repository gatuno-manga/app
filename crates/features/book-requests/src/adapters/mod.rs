//! Adapters layer of the book-requests feature: implementations of the ports. Only this layer
//! imports a capability crate.

mod accounts;
mod cache;
mod requests;
mod server;
mod wire;

pub use crate::adapters::accounts::SessionAccounts;
pub use crate::adapters::cache::MIGRATIONS;
pub use crate::adapters::requests::ServerRequests;
pub use crate::adapters::server::HttpServer;
