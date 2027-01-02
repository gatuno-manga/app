//! The app-lock feature crate.
//!
//! [`AppLock::open_page`] builds the [`Page`] of the app lock settings (#595): the three lock
//! values of `preferences`, whether the device can authenticate and whether a prompt shows. The
//! cover and the lock state machine are the app crate's (#429); they follow the same values.
//!
//! - Everything the state holds is in memory, so it is whole at the first read, for a guest and
//!   with no server (`LOCK-O1`). The state changes when a value is stored, never before.
//! - Turning the lock on or off asks first for what unlocks the app now. A lock that turns on is
//!   one the user has just opened, and it does not cover the open app: it locks at the next
//!   return after the grace period.
//! - Turning the fallback off asks for a biometric alone, so a device where none works keeps it.
//!   Turning it on asks for a biometric or the screen lock: it makes the lock weaker, and it is
//!   the way out for a person whose biometric is gone, broken or locked out while the app is open.
//! - A shorter grace period is stored with no prompt. A longer one makes the lock weaker, so it
//!   asks for what unlocks the app now, and so does any choice while the stored one cannot be
//!   read. There is one only while the lock is on. The lock state machine reads it when the app
//!   returns, so a new one holds from the next return on.
//! - One change that needs a proof is under way at a time, whichever page asked. Its prompt is its
//!   own, never one somebody opened for the cover, and the proof counts only while the same page
//!   shows, for the same user, with no time in the background since the tap.
//! - A change writes one value, so a failed write leaves the lock as it was. The one that turns
//!   the lock off also starts over when the key of the values is gone.
//! - When the values were lost, or the reset of the cover wrote them, a choice can be back at
//!   its default. The page says so until a page showed it once ([`Page::told_choices`]); the
//!   notice after the unlock ([`AppLock::choices`]) also ends when it is answered
//!   ([`AppLock::answer_choices`]).
//! - What is logged of a change is the type of a failure, never a value.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_device::Device;
use gatuno_preferences::{LockChoices, Settings, Watch};
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{AppPresence, DeviceValues, GateProver};
pub use crate::application::Page;
use crate::application::{Desk, Parts};

/// What the app-lock object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The lock values.
    pub preferences: Arc<Settings>,
    /// The prompt gate, the lifecycle and "device can authenticate".
    pub device: Arc<Device>,
    /// The session, whose user a proof belongs to.
    pub session: Arc<Session>,
    /// The runtime the pages and the writes work on.
    pub runtime: Handle,
}

/// The app-lock feature object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct AppLock {
    desk: Arc<Desk>,
    runtime: Handle,
}

impl AppLock {
    /// Builds the object and starts the task that runs the reads and writes.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let parts = Parts {
            settings: wiring.preferences,
            device: Arc::new(DeviceValues::new(Arc::clone(&wiring.device))),
            prover: Arc::new(GateProver::new(Arc::clone(&wiring.device))),
            presence: Arc::new(AppPresence::new(wiring.device, wiring.session)),
        };
        Self {
            desk: Arc::new(Desk::open(parts, &wiring.runtime)),
            runtime: wiring.runtime,
        }
    }

    /// A page of the app lock settings. It takes no input and returns before any I/O.
    #[must_use]
    pub fn open_page(&self) -> Page {
        Page::open(Arc::clone(&self.desk), &self.runtime)
    }

    /// What the notice after an unlock has to say of the choices, watchable: replaced until the
    /// notice is answered or a page showed it. It reads memory only.
    #[must_use]
    pub fn choices(&self) -> Watch<LockChoices> {
        self.desk.notice()
    }

    /// The person answered the notice: it is not said again in this process until a choice is
    /// lost again. The page still says it. It touches memory only.
    pub fn answer_choices(&self) {
        self.desk.answer_notice();
    }
}
