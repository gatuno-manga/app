//! Application layer of the app-lock feature: use cases.

mod desk;
mod page;
mod prove_user;
mod queue;

pub use crate::application::desk::{Desk, Parts};
pub use crate::application::page::Page;
pub use crate::application::prove_user::ProveUser;
