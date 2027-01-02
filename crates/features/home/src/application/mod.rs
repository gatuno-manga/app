//! Application layer of the home feature: use cases.
//!
//! [`LatestScreen`] is the object of the reading history (#132).
//!
//! [`Screen`] is the object of the home screen (decision 10): built with no input, a state a
//! subscriber sees at once, and the commands reload and retry. It owns three tasks on the
//! runtime of `Core`, all ended by [`Screen::close`]: one per group of sections (the three
//! lists, and continue reading), which load them, and one that watches `session`, `http` and
//! the sensitive-content setting and tells the other two.

mod board;
mod desk;
mod feed;
mod groups;
mod latest;
mod readings;
mod recency;
mod screen;

pub use crate::application::latest::{LatestPorts, LatestScreen, LatestWatch};
pub use crate::application::screen::{Ports, Screen};
