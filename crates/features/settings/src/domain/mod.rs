//! Domain layer of the settings feature: the state of the hub, the changes it takes and the
//! ports it works through.

mod change;
mod ports;
mod state;

pub use crate::domain::change::{Change, WriteError};
pub use crate::domain::ports::{Changes, PortFuture, ScreenLock, ScreenLockPort, Server, Users};
pub use crate::domain::state::{Card, Entry, Facts, Known, State};
