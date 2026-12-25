//! The profile page (#416) over the real `account`, `session` and `http` crates: the in-memory
//! store, the fake secret store and `HttpMock` as the server.
//!
//! What needs a moment the real crates do not show (the bytes of a stopped upload, a change of
//! user between the pick and the send) is tested over scripted ports in `scripted`.

#![cfg(test)]

pub mod ending;
pub mod identity;
pub mod main_thread;
pub mod rig;
pub mod scripted;
pub mod uploads;
