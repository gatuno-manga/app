//! Application layer of the settings feature: use cases.

mod desk;
mod download_rules;

pub use crate::application::desk::Desk;
pub use crate::application::download_rules::{DownloadRulesScreen, StateWatch};
