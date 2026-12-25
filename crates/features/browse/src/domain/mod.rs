//! Domain layer of the browse feature: the query, its sort, the state of the list and the ports.
//!
//! It imports `gatuno-core`, `gatuno-content` (the book list it reads) and std only.

mod ports;
mod query;
mod sort;
mod state;

pub use crate::domain::ports::{Books, PortFuture, Scope, Watcher, Watching};
pub use crate::domain::query::{DEBOUNCE, PAGE_SIZE, Query};
pub use crate::domain::sort::Sort;
pub use crate::domain::state::{Failure, Load, More, State};
