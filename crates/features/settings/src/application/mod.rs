//! Application layer of the settings feature: the screen objects, the state the hub joins, its
//! queue of writes, the desk of the download rules and the diagnostics of the about page.

mod desk;
mod diagnostics;
mod download_rules;
mod screen;
mod sources;
mod writer;

pub use crate::application::desk::Desk;
pub use crate::application::diagnostics::Diagnostics;
pub use crate::application::download_rules::{DownloadRulesScreen, RulesWatch};
pub use screen::Screen;
pub use sources::Sources;
pub use writer::Writer;
