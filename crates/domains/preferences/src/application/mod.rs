//! Application layer of the preferences crate: the watchable values and the settings object.

mod document;
mod lock_turn;
mod reader_document;
mod setting;
mod settings;
mod watch;

pub use lock_turn::LockTurn;
pub use setting::Setting;
pub use settings::Settings;
pub use watch::Watch;
