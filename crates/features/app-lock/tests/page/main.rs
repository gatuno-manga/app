//! The app lock page over the real `gatuno-device` with the scripted prompt, the real
//! `gatuno-preferences` on a temporary directory with the fake secret store, and a session.

#![cfg(test)]

pub mod log;
pub mod main_thread;
pub mod proof;
pub mod rig;
pub mod slow_store;
pub mod state;
pub mod values;
pub mod waits;
