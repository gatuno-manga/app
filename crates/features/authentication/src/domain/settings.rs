//! The MFA settings page (`SET-C11`): its state, what the server hands out, and the port.
//!
//! The state holds no secret: it says that a set-up or backup codes are there, and the object of
//! the page hands them out by name. So nothing that prints a state prints them.

use std::fmt;
use std::sync::Arc;

use gatuno_core::{ErrorCode, UserId};

use crate::domain::{Code, CodeError, Failure, PortFuture, Secrets};

/// Whether the second factor is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotpStatus {
    /// Off.
    Disabled,
    /// On.
    Enabled {
        /// How many backup codes are left.
        backup_codes: u32,
    },
}

/// What the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfaPhase {
    /// The status is being read and nothing is known.
    Loading,
    /// The status could not be read; the failure says why (`SET-O3`).
    Unavailable,
    /// The status.
    Status(TotpStatus),
    /// A set-up waits for its first code. The second factor is off meanwhile, also when it was
    /// on before: reconfiguring turns it off first.
    Setup,
    /// The second factor is on and its backup codes are shown, this once.
    BackupCodes,
}

/// What the page is doing. A command sent meanwhile is ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfaActivity {
    /// Nothing.
    Idle,
    /// Reading the status.
    Loading,
    /// Starting a set-up, to enable or to reconfigure; the latter turns the second factor off
    /// first.
    StartingSetup,
    /// Confirming the set-up with a code.
    ConfirmingSetup,
    /// Turning the second factor off.
    Disabling,
}

/// Why a use case of the page failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MfaFailure {
    /// Nobody is signed in. Nothing was sent.
    NotSignedIn,
    /// The code is wrong, or was used before.
    WrongCode,
    /// The second factor is on, and the answer with its backup codes never came: nobody has seen
    /// them. Reconfiguring makes new ones.
    CodesNotSeen,
    /// The server starts no set-up because the second factor is on: it was turned on elsewhere
    /// since the page read the status.
    AlreadyOn,
    /// Any other failure; never [`Failure::InvalidCredentials`].
    Other(Failure),
}

/// Whether an earlier confirmation of the set-up may have worked with nobody seeing the backup
/// codes. It is remembered until the status or new codes settle it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmation {
    /// No.
    Settled,
    /// Its answer was lost or not understood.
    InDoubt,
}

impl MfaFailure {
    /// Whether what the page knows may be wrong after this failure, so the status is read again:
    /// the server may have done what it was asked, or it is in another state than the page
    /// thinks. A refused access token is one too: reading the status renews it, which a request
    /// with a code never does (`AUTH-C17`).
    #[must_use]
    pub const fn leaves_doubt(self) -> bool {
        self.may_have_worked()
            || self.is_access()
            || matches!(self, Self::AlreadyOn | Self::Other(Failure::Rejected))
    }

    /// Whether the server may have done what it was asked.
    #[must_use]
    pub const fn may_have_worked(self) -> bool {
        matches!(
            self,
            Self::Other(
                Failure::NoAnswer | Failure::Unexpected | Failure::Failed(ErrorCode::ServerError)
            )
        )
    }

    /// Whether the server refused the access token, so it did nothing.
    #[must_use]
    pub const fn is_access(self) -> bool {
        matches!(self, Self::Other(Failure::Failed(ErrorCode::Unauthorized)))
    }
}

/// The state of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MfaSettingsState {
    /// What it shows.
    pub phase: MfaPhase,
    /// What it is doing.
    pub activity: MfaActivity,
    /// What is wrong with the code of the last command, which was not sent.
    pub code_error: Option<CodeError>,
    /// Why the last command failed. It stays until the next one; a retry keeps it while it runs.
    pub failure: Option<MfaFailure>,
    /// What is remembered of an earlier confirmation. The screen does not need it: when it
    /// matters the failure is [`MfaFailure::CodesNotSeen`].
    pub confirmation: Confirmation,
}

impl MfaSettingsState {
    /// The page at `phase`, with nothing running.
    #[must_use]
    pub const fn at(phase: MfaPhase) -> Self {
        Self {
            phase,
            activity: MfaActivity::Idle,
            code_error: None,
            failure: None,
            confirmation: Confirmation::Settled,
        }
    }

    /// The first state: the status is being read.
    #[must_use]
    pub const fn loading() -> Self {
        Self::at(MfaPhase::Loading).doing(MfaActivity::Loading)
    }

    /// The page of a guest.
    #[must_use]
    pub const fn signed_out() -> Self {
        Self::at(MfaPhase::Unavailable).failed(MfaFailure::NotSignedIn)
    }

    /// This state with `activity`.
    #[must_use]
    pub const fn doing(mut self, activity: MfaActivity) -> Self {
        self.activity = activity;
        self
    }

    /// This state with `failure`.
    #[must_use]
    pub const fn failed(mut self, failure: MfaFailure) -> Self {
        self.failure = Some(failure);
        self
    }

    /// This state remembering `confirmation`.
    #[must_use]
    pub const fn recalling(mut self, confirmation: Confirmation) -> Self {
        self.confirmation = confirmation;
        self
    }

    /// This state with an error of the code field.
    #[must_use]
    pub const fn refused(mut self, error: CodeError) -> Self {
        self.code_error = Some(error);
        self
    }
}

/// What a set-up hands to an authenticator app. It never prints either text, and it is not
/// `Clone`, so the one copy can be wiped.
#[derive(PartialEq, Eq)]
pub struct SetupKey {
    /// The secret, for typing.
    pub secret: String,
    /// The `otpauth://` link, which holds the secret and the email.
    pub link: String,
}

impl Secrets for SetupKey {
    fn wipe(&mut self, wipe: fn(&mut String)) {
        wipe(&mut self.secret);
        wipe(&mut self.link);
    }
}

impl fmt::Debug for SetupKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("SetupKey(<redacted>)")
    }
}

/// The backup codes. It never prints them.
#[derive(PartialEq, Eq)]
pub struct BackupCodes(pub Vec<String>);

impl Secrets for BackupCodes {
    fn wipe(&mut self, wipe: fn(&mut String)) {
        self.0.iter_mut().for_each(wipe);
    }
}

impl fmt::Debug for BackupCodes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("BackupCodes(<redacted>)")
    }
}

/// Whose settings the page shows.
pub trait Visitors: Send + Sync + fmt::Debug {
    /// Who is signed in. It touches memory only.
    fn user(&self) -> Option<UserId>;

    /// The changes of the auth state from now on.
    fn changes(&self) -> Box<dyn Changes>;

    /// The settings of who is signed in, `None` for a guest. It can wait for the secret store, so
    /// it is not for the main thread.
    fn visit(&self) -> Option<Arc<dyn Visit>>;
}

/// The changes of the auth state.
pub trait Changes: Send {
    /// Waits for the next one. `false` when the session is gone.
    fn next(&mut self) -> PortFuture<'_, bool>;
}

/// The settings of one user in one session. Under another session every request of it fails with
/// [`Failure::Superseded`] and is not sent.
pub trait Visit: Send + Sync + fmt::Debug {
    /// Whose they are.
    fn user(&self) -> &UserId;

    /// Whether the session is still the same. It can wait for the secret store.
    fn is_current(&self) -> bool;

    /// Reads the status.
    fn status(&self) -> PortFuture<'_, Result<TotpStatus, MfaFailure>>;

    /// Starts a set-up. A server refuses it while the second factor is on
    /// ([`MfaFailure::AlreadyOn`]); one before that change turns the second factor off.
    fn begin(&self) -> PortFuture<'_, Result<SetupKey, MfaFailure>>;

    /// Turns the second factor on with the first code of the set-up.
    fn confirm<'port>(
        &'port self,
        code: &'port Code,
    ) -> PortFuture<'port, Result<BackupCodes, MfaFailure>>;

    /// Turns the second factor off with a TOTP or backup code.
    fn disable<'port>(&'port self, code: &'port Code) -> PortFuture<'port, Result<(), MfaFailure>>;
}
