//! Domain layer of the settings feature: the state of the hub, the changes it takes, the ports it
//! works through, what the page of the download rules shows and the port of the log files.

mod change;
mod diagnostics;
mod ports;
mod rules;
mod state;

pub use crate::domain::change::{Change, WriteError};
pub use crate::domain::diagnostics::LogFiles;
pub use crate::domain::ports::{Changes, PortFuture, ScreenLock, ScreenLockPort, Server, Users};
pub use crate::domain::rules::{RulesPhase, RulesState, ShownRules};
pub use crate::domain::state::{Card, Entry, Facts, Known, State};
