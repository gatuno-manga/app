//! The mapping of the states of the screens to what crosses the FFI.

use std::time::Duration;

use gatuno_authentication::domain as model;
use gatuno_core::ErrorCode;

use super::{
    ConfirmationFieldError, EmailFieldError, FormActivity, MfaChallengeFailure,
    MfaChallengeOutcome, MfaChallengeState, MfaCodeFieldError, MfaSettingsActivity,
    MfaSettingsFailure, MfaSettingsPhase, MfaSettingsState, NewPasswordFieldError,
    PasswordFieldError, SignInFailure, SignInNotice, SignInOutcome, SignInState, SignUpOutcome,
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
        (Failure::NoAnswer, SignInFailure::NoAnswer),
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
        (Outcome::Unconfirmed, SignUpOutcome::Unconfirmed),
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
fn each_end_of_a_challenge_crosses_as_its_own() {
    use model::ChallengeFailure as Failure;
    let failed = |failure| MfaChallengeOutcome::Failed { failure };
    let offline = SignInFailure::Offline;
    let cases = [
        (Failure::NoChallenge, MfaChallengeFailure::NoChallenge),
        (Failure::Expired, MfaChallengeFailure::Expired),
        (Failure::WrongCode, MfaChallengeFailure::WrongCode),
        (
            Failure::Other(model::Failure::Offline),
            MfaChallengeFailure::Other { failure: offline },
        ),
    ];
    for (failure, wanted) in cases {
        let outcome = model::ChallengeOutcome::Failed(failure);
        let state = MfaChallengeState::from(model::ChallengeState::ended(outcome));
        assert_eq!(state.outcome, Some(failed(wanted)));
    }
    let signed_in = model::ChallengeState::ended(model::ChallengeOutcome::SignedIn);
    let state = MfaChallengeState::from(signed_in);
    assert_eq!(state.outcome, Some(MfaChallengeOutcome::SignedIn));
}

#[test]
fn a_challenge_that_was_not_sent_keeps_its_field_error() {
    let refused = model::ChallengeState::invalid(model::CodeError::Malformed);
    let wanted = MfaChallengeState {
        activity: FormActivity::Idle,
        code_error: Some(MfaCodeFieldError::Malformed),
        outcome: None,
    };
    assert_eq!(MfaChallengeState::from(refused), wanted);
}

#[test]
fn each_phase_of_the_settings_crosses_as_its_own() {
    let enabled = model::TotpStatus::Enabled { backup_codes: 3 };
    let cases = [
        (model::MfaPhase::Loading, MfaSettingsPhase::Loading),
        (model::MfaPhase::Unavailable, MfaSettingsPhase::Unavailable),
        (
            model::MfaPhase::Status(model::TotpStatus::Disabled),
            MfaSettingsPhase::Disabled,
        ),
        (
            model::MfaPhase::Status(enabled),
            MfaSettingsPhase::Enabled {
                backup_codes_left: 3,
            },
        ),
        (model::MfaPhase::Setup, MfaSettingsPhase::Setup),
        (model::MfaPhase::BackupCodes, MfaSettingsPhase::BackupCodes),
    ];
    for (phase, wanted) in cases {
        let state = MfaSettingsState::from(model::MfaSettingsState::at(phase));
        assert_eq!(state.phase, wanted);
        assert_eq!(state.activity, MfaSettingsActivity::Idle);
    }
}

#[test]
fn a_failure_of_the_settings_keeps_its_reason() {
    let guest = MfaSettingsState::from(model::MfaSettingsState::signed_out());
    assert_eq!(guest.failure, Some(MfaSettingsFailure::NotSignedIn));
    let server = model::Failure::Failed(ErrorCode::ServerError);
    let failure = model::MfaFailure::Other(server);
    let failed = model::MfaSettingsState::at(model::MfaPhase::Setup).failed(failure);
    let code = ErrorCode::ServerError;
    let wanted = MfaSettingsFailure::Other {
        failure: SignInFailure::Failed { code },
    };
    assert_eq!(MfaSettingsState::from(failed).failure, Some(wanted));
    let wrong = MfaSettingsFailure::from(model::MfaFailure::WrongCode);
    assert_eq!(wrong, MfaSettingsFailure::WrongCode);
}

#[test]
fn the_notice_crosses() {
    let notice = SignInNotice::from(model::Notice::ChallengeExpired);
    assert_eq!(notice, SignInNotice::ChallengeExpired);
}
