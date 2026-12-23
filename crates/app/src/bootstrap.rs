//! The bootstrap file and the server probe (#402).
//!
//! [`entry`] is the filesystem-only step of the start order. Until #402 fills it, it reads
//! nothing and answers a first start.

use gatuno_core::{DeviceId, ServerAddress};

use crate::config::Config;
use crate::sign_out::ClearSessionPending;

/// Where the app lands after the last server change (case (d) of #551).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    /// No landing: the usual start destination.
    None,
    /// The sign-in screen.
    SignIn,
    /// Home.
    Home,
}

/// What the start reads from the bootstrap file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bootstrap {
    /// The server address, `None` before first set-up.
    pub server: Option<ServerAddress>,
    /// The device id.
    pub device_id: DeviceId,
    /// Whether a sign-out could not clear the persisted session.
    pub clear_session: ClearSessionPending,
    /// The landing input.
    pub landing: Landing,
}

/// Why the bootstrap file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BootstrapError {
    /// The file is unreadable or newer than this build knows.
    #[error("the bootstrap file is unreadable")]
    Unreadable,
}

/// The bootstrap entry. Opens no database and builds no crate.
///
/// # Errors
///
/// Never, until #402 reads the file.
pub fn entry(config: &Config) -> Result<Bootstrap, BootstrapError> {
    Ok(Bootstrap {
        server: None,
        device_id: config.device_id_candidate.clone(),
        clear_session: ClearSessionPending::None,
        landing: Landing::None,
    })
}
