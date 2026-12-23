//! Application layer of the content crate: what a caller asks of the books. It reaches the
//! server and the store only through the port of `domain`.

mod content;
mod covers;

pub use crate::application::content::Content;
pub use crate::application::covers::Covers;
