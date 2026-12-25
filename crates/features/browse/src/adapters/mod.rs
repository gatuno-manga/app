//! Adapters layer of the browse feature: the ports over `content` and `session`.

mod books;
mod scope;

pub use crate::adapters::books::ContentBooks;
pub use crate::adapters::scope::SessionScope;
