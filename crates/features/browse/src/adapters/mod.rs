//! Adapters layer of the browse feature: the ports over `content`, `http`, `session` and
//! `store`.

mod books;
mod labels;
mod layout;
mod positions;
mod reach;
mod scope;

pub use crate::adapters::books::ContentBooks;
pub use crate::adapters::labels::ContentLabels;
pub use crate::adapters::layout::{MIGRATIONS, StoredLayout};
pub use crate::adapters::positions::StoredPositions;
pub use crate::adapters::reach::HttpReach;
pub use crate::adapters::scope::SessionScope;
