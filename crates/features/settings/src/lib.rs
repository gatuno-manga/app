//! The settings feature crate.
//!
//! [`Settings::open_download_rules`] builds the page of the download rules (#467): one rule for
//! each book type, read from and written through `preferences`. The page calls nothing of
//! `downloads`, which watches the same value and applies it.
//!
//! - A choice shows at once and is stored after it, in the order of the taps. When its write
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
//! Commands, constructors and `state()` touch memory only: Kotlin calls them on the main thread.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use tokio::runtime::Handle;

use crate::application::{Desk, DownloadRulesScreen};

/// What the settings object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The kept settings.
    pub preferences: Arc<gatuno_preferences::Settings>,
    /// The runtime the writes run on.
    pub runtime: Handle,
}

/// The settings feature object, built once by `gatuno-ffi` in tier order. It builds the screens
/// and keeps what the pages of one kind share.
#[derive(Debug)]
pub struct Settings {
    rules: Arc<Desk>,
}

impl Settings {
    /// Builds the object over the preferences.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        Self {
            rules: Arc::new(Desk::open(wiring.preferences, wiring.runtime)),
        }
    }

    /// A page of the download rules. It takes no input and returns before any I/O.
    #[must_use]
    pub fn open_download_rules(&self) -> DownloadRulesScreen {
        DownloadRulesScreen::open(Arc::clone(&self.rules))
    }
}
