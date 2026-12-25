//! Domain layer of the authentication feature: the form rules, the states of the two screens and
//! the port they send through.

mod email;
mod input;
mod ports;
mod state;

pub use crate::domain::email::EmailError;
pub use crate::domain::input::{
    Account, ConfirmationError, NewPasswordError, PasswordError, SignInErrors, SignInInput,
    SignUpErrors, SignUpInput,
};
pub use crate::domain::ports::{Attempt, Entered, Entrance, Landing, PortFuture};
pub use crate::domain::state::{
    Activity, Failure, SignInOutcome, SignInState, SignUpOutcome, SignUpState,
};
