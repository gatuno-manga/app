//! Adapters layer of the app-lock feature: implementations of the ports over `device` and `session`.

mod device;
mod gate;
mod presence;

pub use crate::adapters::device::DeviceValues;
pub use crate::adapters::gate::GateProver;
pub use crate::adapters::presence::AppPresence;
