//! The mapping of the states of sign-in and sign-up to what crosses the FFI.

use std::time::Duration;

use gatuno_authentication::domain as model;
use gatuno_core::ErrorCode;

use super::{
    ConfirmationFieldError, EmailFieldError, FormActivity, NewPasswordFieldError,
    PasswordFieldError, SignInFailure, SignInOutcome, SignInState, SignUpForm, SignUpOutcome,
    SignUpState,
};

#[test]
fn a_busy_form_has_no_error_and_no_outcome() {
    let wanted = SignInState {
        activity: FormActivity::Busy,
        email_error: None,
        password_error: None,
        outcome: None,
    };
    assert_eq!(SignInState::from(model::SignInState::busy()), wanted);
}

#[test]
fn a_field_error_of_sign_in_stays_on_its_field() {
    let state = SignInState::from(model::SignInState::invalid(model::SignInErrors {
        email: Some(model::EmailError::Malformed),
        password: Some(model::PasswordError::TooShort),
    }));
    let wanted = SignInState {
        activity: FormActivity::Idle,
        email_error: Some(EmailFieldError::Malformed),
        password_error: Some(PasswordFieldError::TooShort),
        outcome: None,
    };
    assert_eq!(state, wanted);
}

#[test]
fn a_field_error_of_sign_up_stays_on_its_field() {
    let state = SignUpState::from(model::SignUpState::invalid(model::SignUpErrors {
        email: Some(model::EmailError::Missing),
        password: Some(model::NewPasswordError::NoLowercase),
        confirmation: Some(model::ConfirmationError::Mismatch),
    }));
    let wanted = SignUpState {
        activity: FormActivity::Idle,
        email_error: Some(EmailFieldError::Missing),
        password_error: Some(NewPasswordFieldError::NoLowercase),
        confirmation_error: Some(ConfirmationFieldError::Mismatch),
        outcome: None,
    };
    assert_eq!(state, wanted);
}

#[test]
fn a_rate_limit_keeps_its_wait_in_seconds() {
    let wait = Some(Duration::from_secs(42));
    let wanted = SignInFailure::RateLimited {
        wait_seconds: Some(42),
    };
    let limited = model::Failure::RateLimited { wait };
    assert_eq!(SignInFailure::from(limited), wanted);
}

#[test]
fn every_other_failure_maps() {
    use model::Failure;
    let code = ErrorCode::Tls;
    let pairs = [
        (
            Failure::InvalidCredentials,
            SignInFailure::InvalidCredentials,
        ),
        (Failure::Rejected, SignInFailure::Rejected),
        (Failure::Offline, SignInFailure::Offline),
        (Failure::Unexpected, SignInFailure::Unexpected),
        (Failure::NotStored, SignInFailure::NotStored),
        (Failure::Superseded, SignInFailure::Superseded),
        (Failure::Failed(code), SignInFailure::Failed { code }),
    ];
    for (failure, wanted) in pairs {
        assert_eq!(SignInFailure::from(failure), wanted);
    }
}

#[test]
fn every_outcome_of_sign_in_maps() {
    use model::SignInOutcome as Outcome;
    let failure = SignInFailure::Offline;
    let pairs = [
        (Outcome::SignedIn, SignInOutcome::SignedIn),
        (Outcome::MfaRequired, SignInOutcome::MfaRequired),
        (
            Outcome::Failed(model::Failure::Offline),
            SignInOutcome::Failed { failure },
        ),
    ];
    for (outcome, wanted) in pairs {
        assert_eq!(SignInOutcome::from(outcome), wanted);
    }
}

#[test]
fn every_outcome_of_sign_up_maps() {
    use model::SignUpOutcome as Outcome;
    let (offline, failure) = (model::Failure::Offline, SignInFailure::Offline);
    let pairs = [
        (Outcome::SignedIn, SignUpOutcome::SignedIn),
        (Outcome::MfaRequired, SignUpOutcome::MfaRequired),
        (Outcome::Failed(offline), SignUpOutcome::Failed { failure }),
        (
            Outcome::AccountCreated(offline),
            SignUpOutcome::AccountCreated { failure },
        ),
    ];
    for (outcome, wanted) in pairs {
        assert_eq!(SignUpOutcome::from(outcome), wanted);
    }
}

#[test]
fn the_sign_up_form_does_not_print_its_values() {
    let form = SignUpForm {
        email: "ada@example.com".to_owned(),
        password: "MyP@ssw0rd".to_owned(),
        confirmation: "MyP@ssw0rd".to_owned(),
    };
    assert_eq!(format!("{form:?}"), "SignUpForm(<redacted>)");
}
