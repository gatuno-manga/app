//! `UniFFI` bindings of the `bootstrap` module of the app crate (#402): the first set-up
//! command, the minimum api version it checks, and the typed errors.
//!
//! The command is an export of the `app` object (`app.rs` holds what it needs); the file, the
//! probe and the rules are in the app crate, so this file holds no logic. No variant or field
//! is named like a Kotlin standard type (`List`, `Map`, `Set`, `Result`, `Error`): the
//! generated code would shadow it.

use gatuno_app::bootstrap::{self, ApiVersion, FirstSetup};
use gatuno_app::navigation::Navigation;
use gatuno_core::ErrorCode;

use crate::app::App;

/// An api version, `major.minor.patch`.
#[uniffi::remote(Record)]
pub struct ApiVersion {
    /// The major number.
    pub major: u32,
    /// The minor number.
    pub minor: u32,
    /// The patch number.
    pub patch: u32,
}

/// The first api release the app works with. Provisional until #496 sets the final value.
#[uniffi::export]
#[must_use]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and uniffi reads the item"
)]
pub(crate) const fn minimum_api_version() -> ApiVersion {
    bootstrap::MINIMUM_API
}

/// Why first set-up failed (`WELC-G3`). Kotlin shows one string per case and never the case
/// itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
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
    /// The certificate of the server is not trusted.
    #[error("untrusted certificate")]
    Tls,
    /// The address redirects to another host or to http; it is not followed.
    #[error("redirected")]
    Redirected,
    /// `http://host` redirects to `https://host`; the shell offers the address with https.
    #[error("redirected to https")]
    RedirectedToHttps {
        /// The port of the https address, `None` for the default.
        port: Option<u16>,
    },
    /// The server answered and its api is older than the minimum.
    #[error("server too old")]
    ServerTooOld,
    /// A server is already saved: a later change goes through the server change.
    #[error("a server is already set")]
    AlreadySet,
    /// The probe passed and the address could not be saved.
    #[error("could not save")]
    CouldNotSave,
    /// A shared code: the gate refused the command, or the core stopped while it ran.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for FirstSetupError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<bootstrap::FirstSetupError> for FirstSetupError {
    fn from(error: bootstrap::FirstSetupError) -> Self {
        use bootstrap::FirstSetupError as Source;
        match error {
            Source::InvalidUrl => Self::InvalidUrl,
            Source::Unreachable => Self::Unreachable,
            Source::NotGatunoServer => Self::NotGatunoServer,
            Source::Tls => Self::Tls,
            Source::Redirected => Self::Redirected,
            Source::RedirectedToHttps { port } => Self::RedirectedToHttps { port },
            Source::ServerTooOld => Self::ServerTooOld,
            Source::AlreadySet => Self::AlreadySet,
            Source::CouldNotSave => Self::CouldNotSave,
        }
    }
}

#[uniffi::export]
impl App {
    /// First set-up: validates `url`, probes it, saves it and hands it to the client, with no
    /// restart. Fails when a server is already saved.
    ///
    /// # Errors
    ///
    /// The typed failure, or the code of the gate.
    pub async fn first_set_up(&self, url: String) -> Result<(), FirstSetupError> {
        let setup = self.first_set_up_handle();
        let navigation = self.navigation().clone();
        let gate = self.gate().clone();
        gate.run(set_up(setup, navigation, url)).await
    }
}

async fn set_up(
    setup: FirstSetup,
    navigation: Navigation,
    url: String,
) -> Result<(), FirstSetupError> {
    setup.run(&url).await.map_err(FirstSetupError::from)?;
    // The start destination changes from welcome to home (`WELC-C5`).
    navigation.server_saved();
    Ok(())
}

#[cfg(test)]
mod tests {
    use gatuno_app::bootstrap::FirstSetupError as Source;

    use super::FirstSetupError;

    #[test]
    fn every_failure_of_the_crate_has_its_own_case() {
        let pairs = [
            (Source::InvalidUrl, FirstSetupError::InvalidUrl),
            (Source::Unreachable, FirstSetupError::Unreachable),
            (Source::NotGatunoServer, FirstSetupError::NotGatunoServer),
            (Source::Tls, FirstSetupError::Tls),
            (Source::Redirected, FirstSetupError::Redirected),
            (
                Source::RedirectedToHttps { port: Some(8443) },
                FirstSetupError::RedirectedToHttps { port: Some(8443) },
            ),
            (Source::ServerTooOld, FirstSetupError::ServerTooOld),
            (Source::AlreadySet, FirstSetupError::AlreadySet),
            (Source::CouldNotSave, FirstSetupError::CouldNotSave),
        ];
        let wrong = pairs
            .iter()
            .filter(|(source, expected)| FirstSetupError::from(*source) != *expected)
            .count();
        assert_eq!(wrong, 0);
    }
}
