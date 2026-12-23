//! Application layer of the content crate: what a caller asks of the books. It reaches the
//! server and the store only through the port of `domain`.

mod chapters;
mod content;
mod rule;

pub use crate::application::content::{Content, Repositories};
