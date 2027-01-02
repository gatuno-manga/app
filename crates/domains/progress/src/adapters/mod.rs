//! Adapters of the progress crate. Only this layer imports a capability crate.
//!
//! The progress rows and read marks live in the store; the migration set is the crate's own.

mod answer;
mod history;
mod positions;
mod rows;
mod schema;
mod scopes;
mod server;
mod signals;
mod store;

pub use crate::adapters::schema::{MIGRATIONS, NEXT_SEQUENCE};
pub use crate::adapters::scopes::SessionScopes;
pub use crate::adapters::server::HttpSync;
pub use crate::adapters::signals::AppSignals;
pub use crate::adapters::store::StoredProgress;
