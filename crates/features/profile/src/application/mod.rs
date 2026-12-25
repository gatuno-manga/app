//! Application layer of the profile feature: use cases.
//!
//! [`Screen`] is the object of the profile page (decision 10): built with no input, a state a
//! subscriber sees at once, and the upload command. One task follows the user, the profile and
//! the refresh, and each upload is a task of its own; [`Screen::close`] ends them all.

mod follow;
mod screen;
mod shared;
mod work;

pub use crate::application::screen::Screen;
pub use crate::application::shared::Ports;
