//! Adapters layer of the app-lock feature: implementations of the ports over `device`.

mod gate;

pub use crate::adapters::gate::GateProver;
