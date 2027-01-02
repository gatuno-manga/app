//! Application layer of the book-details feature: the screen object.
//!
//! [`Screen`] is the object of the book details screen (decision 10): built from the book id of
//! the destination, a state a subscriber sees at once, and the commands load more, switch order
//! and Retry. It loads the book and the first chapters on its own, and rebuilds the join when
//! `progress` or `downloads` change, without fetching the chapter list again. It also takes the
//! download actions (#464), which a task carries out one after the other.

mod acting;
mod asking;
mod choosing;
mod joining;
mod list;
mod loading;
mod resolving;
mod screen;
mod shared;

pub use crate::application::screen::Screen;
pub use crate::application::shared::Ports;
