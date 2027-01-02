//! Application layer of the progress crate: what a caller asks of the local progress. It
//! reaches the store only through the port of `domain`.

mod operations;
mod positions;
mod progress;

pub use crate::application::operations::{Cancelled, Operations, Registration};
pub use crate::application::progress::{Changes, Operation, Progress};
