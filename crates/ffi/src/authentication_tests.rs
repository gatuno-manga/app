//! The mapping of the states of the screens to what crosses the FFI.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_authentication::Wiring;
use gatuno_authentication::domain as model;
use gatuno_core::{ErrorCode, ServerOrigin, UserId};
use gatuno_http::{Config, Http, Reachability, ReplyFuture, SentRequest, WireResponse};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError, Session, TestAuth};
use http::{HeaderMap, StatusCode};
use tokio::runtime::{Builder, Handle};

use super::{
    Authentication, ConfirmationFieldError, EmailFieldError, FormActivity, MfaChallengeFailure,
    MfaChallengeOutcome, MfaChallengeState, MfaCodeFieldError, MfaSettingsActivity,
    MfaSettingsFailure, MfaSettingsPhase, MfaSettingsState, NewPasswordFieldError,
    PasswordFieldError, SignInFailure, SignInNotice, SignInOutcome, SignInState, SignUpOutcome,
    SignUpState,
};
use crate::gate::Gate;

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
    let unseen = MfaSettingsFailure::from(model::MfaFailure::CodesNotSeen);
    assert_eq!(unseen, MfaSettingsFailure::CodesNotSeen);
    let already_on = MfaSettingsFailure::from(model::MfaFailure::AlreadyOn);
    assert_eq!(already_on, MfaSettingsFailure::AlreadyOn);
}

#[test]
fn the_notice_crosses() {
    let notice = SignInNotice::from(model::Notice::ChallengeExpired);
    assert_eq!(notice, SignInNotice::ChallengeExpired);
}

/// A secret store that takes every write.
#[derive(Debug)]
struct Taking;

impl SecretStore for Taking {
    fn read(&self, _address: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }

    fn write(&self, _address: &SecretId, _value: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }

    fn delete(&self, _address: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }

    fn clear_owner(&self, _owner: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

/// The second factor is off, and a set-up has a secret.
fn answer(sent: &SentRequest) -> ReplyFuture {
    let body: &'static [u8] = if sent.url.path().ends_with("/setup") {
        br#"{"secret":"KEY","otpauthUri":"otpauth://totp/x?secret=KEY"}"#
    } else {
        br#"{"totpEnabled":false,"backupCodesRemaining":0}"#
    };
    let wire = WireResponse {
        status: StatusCode::OK,
        headers: HeaderMap::new(),
        body: Bytes::from_static(body),
    };
    Box::pin(std::future::ready(Ok(wire)))
}

fn signed_in(gate: Gate) -> Authentication {
    let origin = ServerOrigin::new("https://gatuno.example").unwrap();
    let auth = TestAuth::SignedIn {
        user_id: UserId::new("123e4567-e89b-12d3-a456-426614174000").unwrap(),
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let session = Session::with_auth_state(Arc::new(Taking), origin.clone(), &auth).unwrap();
    let session = Arc::new(session);
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, |sent| answer(&sent));
    let inner = gatuno_authentication::Authentication::build(Wiring {
        session,
        http: Arc::new(http),
        runtime: Handle::current(),
    });
    Authentication { inner, gate }
}

#[test]
fn finish_wipes_the_secret_also_when_the_gate_refuses() {
    let runtime = Builder::new_multi_thread().enable_all().build().unwrap();
    let _context = runtime.enter();
    let gate = Gate::new(runtime.handle().clone());
    let page = signed_in(gate.clone()).open_mfa_settings().unwrap();
    let mut state = page.screen.watch();
    let off = model::MfaPhase::Status(model::TotpStatus::Disabled);
    let read = state.wait_for(|state| state.phase == off);
    runtime.block_on(read).map(drop).unwrap();
    page.begin_setup().unwrap();
    let set_up = state.wait_for(|state| state.phase == model::MfaPhase::Setup);
    runtime.block_on(set_up).map(drop).unwrap();
    assert_eq!(page.setup_secret(), Ok(Some("KEY".to_owned())));
    gate.refuse(ErrorCode::ChangingServer);
    assert_eq!(page.finish(), Err(ErrorCode::ChangingServer));
    assert_eq!(page.screen.setup_secret(), None);
}
