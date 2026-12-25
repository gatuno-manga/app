//! Adapters layer of the settings feature: implementations of the ports over `session`,
//! `device` and `http`.

mod screen_lock;
mod server;
mod users;

pub use screen_lock::DeviceScreenLock;
pub use server::HttpServer;
pub use users::SessionUsers;
