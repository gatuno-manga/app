//! The bootstrap file and the server probe (#402).
//!
//! [`entry`] is the filesystem-only step of the start order: it reads the file once, builds no
//! crate and opens no database. The file, its fields and its atomic rewrites are in [`file`],
//! the probe in [`probe`] and first set-up in [`first_set_up`].

pub mod file;
pub mod first_set_up;
pub mod probe;

use gatuno_core::{DeviceId, ServerAddress};

pub use file::{
    BootstrapFile, Keep, Landing, Marker, MarkerLanding, ReadError, ShellCleanup, State,
    UpdateError,
};
pub use first_set_up::{FirstSetup, FirstSetupError};
pub use probe::{ApiVersion, ProbeError, probe};

use crate::config::Config;
use crate::sign_out::ClearSessionPending;

/// The minimum api version that first set-up and the server change (#572) pass to the probe:
/// the first api release that contains gatuno-manga/api#176, api#177, api#178 and the status
/// per pushed row.
///
/// The value is provisional: it is not above the newest api release that existed when #402
/// landed (1.18.1), so the probe refuses no server that device verification (#490) can use.
/// #496 sets the final value and checks the release notes against it.
pub const MINIMUM_API: ApiVersion = ApiVersion::new(1, 0, 0);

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
    /// The file is unreadable. It is left untouched.
    #[error("the bootstrap file is unreadable")]
    Unreadable,
    /// The file is of a version above the one this build knows. It is left untouched.
    #[error("the bootstrap file is newer than this build")]
    Newer,
}

impl From<ReadError> for BootstrapError {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::Unreadable => Self::Unreadable,
            ReadError::Newer => Self::Newer,
        }
    }
}

/// The bootstrap entry. Reads the file once, after recovery. A missing file is a first start:
/// no server, the candidate of the config record as device id. It writes nothing.
///
/// # Errors
///
/// [`BootstrapError`] for an unreadable file or a newer version; the file is untouched.
pub fn entry(config: &Config) -> Result<Bootstrap, BootstrapError> {
    let state = BootstrapFile::new(config).read()?;
    Ok(Bootstrap {
        device_id: state.device_id().clone(),
        server: state.server,
        clear_session: state.clear_session,
        landing: state.landing,
    })
}
