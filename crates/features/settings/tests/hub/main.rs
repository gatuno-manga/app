//! The settings hub (#421) over the real `preferences` on a temporary directory, the real
//! `account` on the in-memory store and the real `device` with values the test supplies.

#![cfg(test)]

pub mod card;
pub mod entries;
pub mod log;
pub mod main_thread;
pub mod rig;
pub mod values;
pub mod writes;
