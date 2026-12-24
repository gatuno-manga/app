//! First set-up (#402): validate, probe and save the first server address, with no restart.

use std::sync::Arc;

use gatuno_core::ServerAddress;
use gatuno_http::Http;

use super::file::{BootstrapFile, Keep, State, UpdateError};
use super::probe::{ApiVersion, ProbeError, probe};

/// Why first set-up failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FirstSetupError {
    /// The address is empty or malformed.
    #[error("invalid URL")]
    InvalidUrl,
    /// The server did not answer.
    #[error("unreachable")]
    Unreachable,
    /// Something answered and it is not a Gatuno server.
    #[error("not a Gatuno server")]
    NotGatunoServer,
    /// The certificate is not trusted.
    #[error("untrusted certificate")]
    Tls,
    /// The address redirects to another host or to http; it is not followed.
    #[error("redirected")]
    Redirected,
    /// `http://host` redirects to `https://host`: the shell can suggest https.
    #[error("redirected to https")]
    RedirectedToHttps {
        /// The port of the https address, `None` for the default.
        port: Option<u16>,
    },
    /// The api is older than the minimum.
    #[error("server too old")]
    ServerTooOld,
    /// A server is already saved: a later change goes through the server change.
    #[error("a server is already set")]
    AlreadySet,
    /// The probe passed and the file could not be written; nothing was saved.
    #[error("could not save")]
    CouldNotSave,
}

impl From<ProbeError> for FirstSetupError {
    fn from(error: ProbeError) -> Self {
        match error {
            ProbeError::InvalidUrl => Self::InvalidUrl,
            ProbeError::Unreachable => Self::Unreachable,
            ProbeError::NotGatunoServer => Self::NotGatunoServer,
            ProbeError::Tls => Self::Tls,
            ProbeError::Redirected => Self::Redirected,
            ProbeError::RedirectedToHttps { port } => Self::RedirectedToHttps { port },
            ProbeError::ServerTooOld => Self::ServerTooOld,
        }
    }
}

/// What first set-up needs: the file and the client.
#[derive(Debug, Clone)]
pub struct FirstSetup {
    file: BootstrapFile,
    http: Arc<Http>,
}

impl FirstSetup {
    /// Over the file and the client of this process.
    #[must_use]
    pub const fn new(file: BootstrapFile, http: Arc<Http>) -> Self {
        Self { file, http }
    }

    /// Validates `url`, probes it against [`super::MINIMUM_API`], writes it to the file with no
    /// marker and hands it to `http`, which leaves its "no server" state in this process.
    ///
    /// # Errors
    ///
    /// [`FirstSetupError`]. Nothing is saved and `http` is unchanged on any of them.
    pub async fn run(&self, url: &str) -> Result<(), FirstSetupError> {
        self.run_with(url, super::MINIMUM_API).await
    }

    /// [`FirstSetup::run`] with a minimum of the caller's.
    ///
    /// # Errors
    ///
    /// As [`FirstSetup::run`].
    pub async fn run_with(&self, url: &str, minimum: ApiVersion) -> Result<(), FirstSetupError> {
        self.refuse_when_set()?;
        let address = probe(&self.http, url, minimum).await?;
        // Checked again under the lock, since the probe took time.
        let saved = self.file.update(|state| save_unless_set(state, &address));
        saved_or(saved)?;
        // `set_base_url` fails only when a base URL is already set. The check at the top and the
        // lock above make that unreachable in practice; if it ever happens, the URL is saved
        // and the next start loads it, so nothing is lost.
        self.http
            .set_base_url(address)
            .map_err(|_| FirstSetupError::AlreadySet)
    }

    fn refuse_when_set(&self) -> Result<(), FirstSetupError> {
        let saved = self.file.read().ok().and_then(|state| state.server);
        let clear = saved.is_none() && self.http.base_url().is_none();
        clear.then_some(()).ok_or(FirstSetupError::AlreadySet)
    }
}

/// Writes the address when none is saved; the answer says whether it did.
fn save_unless_set(state: &mut State, address: &ServerAddress) -> Keep<bool> {
    if state.server.is_some() {
        return Keep::Unchanged(false);
    }
    state.server = Some(address.clone());
    Keep::Changed(true)
}

const fn saved_or(saved: Result<bool, UpdateError>) -> Result<(), FirstSetupError> {
    match saved {
        // `NotDurable`: the rename happened, so the file holds the URL and this process goes on
        // with it; only the durability of the directory entry is unconfirmed.
        Ok(true) | Err(UpdateError::NotDurable) => Ok(()),
        Ok(false) => Err(FirstSetupError::AlreadySet),
        Err(_) => Err(FirstSetupError::CouldNotSave),
    }
}
