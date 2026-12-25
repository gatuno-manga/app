//! Application layer of the browse feature: the use cases of the books list.
//!
//! [`Screen`] is the object of the list screen (decision 10): a state a subscriber sees at once,
//! and the commands search, sort, load more, refresh and retry.

mod screen;

pub use crate::application::screen::{Ports, Screen};
