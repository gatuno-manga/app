//! The settings feature crate.
//!
//! [`Settings::open_hub`] builds the [`Screen`] of the settings hub (#421) and of its Appearance and
//! Reading pages (#576): the theme, the sensitive-content choice and the reader values of
//! `preferences`, the profile card of `account`, the host of the server and which entries show.
//! This crate stores nothing itself.
//!
//! - Everything the state holds is local, so it is whole at the first read and the same with the
//!   server unreachable (`SET-O1`). Opening the hub asks the server nothing: `account` fetches
//!   the profile at each sign-in, and the card follows it.
//! - The card is always the join of the user of `session` with the profile of `account` for that
//!   same user: nothing of another user is ever in it, whichever crate has seen a change of
//!   user first.
//! - The app lock entry shows while the device can authenticate or the lock is not off
//!   (`LOCK-C11`). A lock whose switch cannot be read counts as not off: the app stays locked
//!   then, and the page of the entry is where the user turns it off.
//! - The shell reads "device can authenticate" again on each resume and hands it to `device`;
//!   the hub follows that value, so the entry comes and goes while it is open (`LOCK-C10`).
//! - A write goes to `preferences` on a blocking thread, one at a time and in the order of the
//!   calls, whichever screen of this crate sent it. So of two quick choices the last one stays,
//!   also when the first takes long or fails. The reader's sheet has a queue of its own (the
//!   binding of `preferences`): no change of either is lost, but the order between a choice here
//!   and one there is not guaranteed. The state changes when the value is stored, never before, so a
//!   failed write leaves it as it was (`SET-G3`).
//!
//! # The download rules
//!
//! [`Settings::open_download_rules`] builds the page of the download rules (#467): one rule for
//! each book type, read from and written through `preferences`. The page calls nothing of
//! `downloads`, which watches the same value and applies it.
//!
//! - A choice shows at once and is stored after it, in the order of the taps; one that a later
//!   choice of its type replaced before its write began is not stored. When its write
//!   fails, the saved rule shows again and the page that asked counts one failed save. A failed
//!   write that a later choice of the same type replaced changes nothing and is not told
//!   (`SET-C8`).
//! - Every open page shows the same rules, the choices not stored yet included: the back stack of
//!   each tab can hold one. Closing a page does not take its choices back.
//! - The page is ready at once, since `preferences` holds its values in memory. It is loading only
//!   while the settings file exists and could not be read: the rules are then the defaults, not the
//!   saved ones, so no choice is taken, and the open page has the file read again until it works.
//!
//! It works for a guest and with no server: nothing here knows of either (`SET-R2`).
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it. It names the entries only:
//! the destination of each is of the app crate, and the groups and texts are the screen's.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_account::Account;
use gatuno_device::Device;
use gatuno_http::Http;
use gatuno_preferences::Settings as Preferences;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{DeviceScreenLock, HttpServer, SessionUsers};
use crate::application::{Desk, DownloadRulesScreen, Writer};
pub use crate::application::{Screen, Sources};

/// What the settings object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The values the hub shows and changes, and the switch of the app lock.
    pub preferences: Arc<Preferences>,
    /// The profile of the card.
    pub account: Arc<Account>,
    /// The session, whose user the card shows.
    pub session: Arc<Session>,
    /// Whether the device can authenticate.
    pub device: Arc<Device>,
    /// The client, for the address of the server.
    pub http: Arc<Http>,
    /// The runtime the tasks of the screens and the writes run on.
    pub runtime: Handle,
}

/// The settings feature object, built once by `gatuno-ffi` in tier order. The screens of the hub share one
/// queue of writes, and the pages of the download rules one desk.
#[derive(Debug)]
pub struct Settings {
    sources: Sources,
    writer: Writer,
    rules: Arc<Desk>,
    runtime: Handle,
}

impl Settings {
    /// Builds the object and starts the task that runs the writes.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let writer = Writer::start(Arc::clone(&wiring.preferences), &wiring.runtime);
        let rules = Desk::open(Arc::clone(&wiring.preferences), wiring.runtime.clone());
        let sources = Sources {
            preferences: wiring.preferences,
            account: wiring.account,
            users: Arc::new(SessionUsers::new(wiring.session)),
            screen_lock: Arc::new(DeviceScreenLock::new(wiring.device)),
            server: Arc::new(HttpServer::new(wiring.http)),
        };
        Self {
            sources,
            writer,
            rules: Arc::new(rules),
            runtime: wiring.runtime,
        }
    }

    /// A screen of the hub or one of its pages. It takes no input and touches memory only.
    #[must_use]
    pub fn open_hub(&self) -> Screen {
        Screen::open(&self.sources, &self.writer, &self.runtime)
    }

    /// A page of the download rules. It takes no input and returns before any I/O.
    #[must_use]
    pub fn open_download_rules(&self) -> DownloadRulesScreen {
        DownloadRulesScreen::open(Arc::clone(&self.rules))
    }
}
