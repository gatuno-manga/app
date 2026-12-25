//! Domain layer of the authentication feature: the form rules, the states of the screens and the
//! ports they send through.

mod challenge;
mod email;
mod input;
mod ports;
mod secret;
mod settings;
mod state;

pub use crate::domain::challenge::{
    ChallengeFailure, ChallengeOutcome, ChallengeState, Challenges, Code, CodeError, Notice,
    PendingChallenge, Verdict,
};
pub use crate::domain::email::EmailError;
pub use crate::domain::input::{
    Account, ConfirmationError, NewPasswordError, PasswordError, SignInErrors, SignInInput,
    SignUpErrors, SignUpInput,
};
pub use crate::domain::ports::{Attempt, Entered, Entrance, Landing, PortFuture};
pub use crate::domain::secret::Secrets;
pub use crate::domain::settings::{
    BackupCodes, Changes, Confirmation, MfaActivity, MfaFailure, MfaPhase, MfaSettingsState,
    SetupKey, TotpStatus, Visit, Visitors,
};
pub use crate::domain::state::{
    Activity, Failure, SignInOutcome, SignInState, SignUpOutcome, SignUpState,
};
