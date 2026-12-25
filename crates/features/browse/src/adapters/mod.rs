//! Adapters layer of the browse feature: the ports over `content`, `session` and `store`.

mod books;
mod labels;
mod layout;
mod scope;

pub use crate::adapters::books::ContentBooks;
pub use crate::adapters::labels::ContentLabels;
pub use crate::adapters::layout::{MIGRATIONS, StoredLayout};
pub use crate::adapters::scope::SessionScope;
