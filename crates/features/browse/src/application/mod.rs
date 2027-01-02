//! Application layer of the browse feature: the use cases of the books list.
//!
//! [`Screen`] is the object of the list screen (decision 10): a state a subscriber sees at once,
//! and the commands search, sort, load more, refresh and retry, those of the filter sheet and the
//! chips, the layout and the launch intent. [`Layouts`] is the layout choice all screens share.

mod filters;
mod layouts;
mod offline;
mod options;
mod readings;
mod screen;

pub use crate::application::layouts::{LayoutEdit, Layouts};
pub use crate::application::screen::{Ports, Screen};
