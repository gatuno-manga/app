//! The session over the scripted fake secret store (#370).

use std::error::Error;
use std::sync::Arc;

use gatuno_core::{ServerOrigin, UserId};
use gatuno_session::{
    AuthState, Cookies, Credentials, Owner, Secret, SecretStoreError, Session, SessionError,
    SignInError, TestAuth, Token,
};
use gatuno_testkit::FakeSecretStore;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const OTHER: &str = "223e4567-e89b-12d3-a456-426614174000";
/// An unsigned token for `USER` with no roles.
const SIGNED_IN_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W119.sig";

struct World {
    store: Arc<FakeSecretStore>,
    origin: ServerOrigin,
}

fn world() -> Result<World, Box<dyn Error>> {
    Ok(World {
        store: Arc::new(FakeSecretStore::new()),
        origin: ServerOrigin::new("https://gatuno.example")?,
    })
}

fn signed_in(user: &str, expires_at: u64) -> Result<TestAuth, Box<dyn Error>> {
    Ok(TestAuth::SignedIn {
        user_id: UserId::new(user)?,
        roles: vec!["admin".to_owned(), "reader".to_owned()],
        expires_at,
    })
}

impl World {
    fn session(&self, auth: &TestAuth) -> Result<Session, SessionError> {
        Session::with_auth_state(self.store.clone(), self.origin.clone(), auth)
    }

    fn restart(&self) -> Result<Session, SessionError> {
        Session::with_auth_state(
            self.store.clone(),
            self.origin.clone(),
            &TestAuth::SignedOut,
        )
    }

    fn credentials(&self, access: &str) -> Credentials {
        Credentials::new(
            self.origin.clone(),
            Token::new(access),
            Token::new("refresh"),
        )
    }

    fn sign_in(&self, session: &Session) -> Result<(), SessionError> {
        session.store_sign_in(self.credentials(SIGNED_IN_TOKEN))
    }

    fn jar(&self) -> Cookies {
        Cookies::new(self.origin.clone(), Secret::new(b"jar".to_vec()))
    }

    fn entries(&self) -> usize {
        self.store.entry_count(Owner::Session)
    }
}

fn user_of(session: &Session) -> Option<String> {
    let state = session.auth_state().current();
    state.user_id().map(ToString::to_string)
}

#[test]
fn a_test_session_starts_signed_out() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    assert_eq!(world.entries(), 0);
}

#[test]
fn the_identity_holds_the_user_id_and_the_roles_only() {
    let world = world().expect("setup");
    let session = world
        .session(&signed_in(USER, 4_000_000_000).expect("setup"))
        .expect("setup");
    let AuthState::SignedIn(identity) = session.auth_state().current() else {
        panic!("expected signed in");
    };
    assert_eq!(identity.user_id().as_str(), USER);
    assert_eq!(identity.roles(), ["admin", "reader"]);
    assert_eq!(session.access_expires_at(), Some(4_000_000_000));
}

#[test]
fn a_cold_start_restores_tokens_cookies_and_state() {
    let world = world().expect("setup");
    world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup")
        .store_cookies(world.jar())
        .expect("setup");
    let second = world.restart().expect("setup");
    assert_eq!(user_of(&second).as_deref(), Some(USER));
    assert!(second.access_token_for(&world.origin).is_some());
    let jar = second
        .cookies_for(&world.origin)
        .ok_or("jar")
        .expect("setup");
    assert_eq!(jar.expose(), b"jar");
}

#[test]
fn a_late_subscriber_sees_the_current_value() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    world.sign_in(&session).expect("setup");
    let late = session.auth_state();
    assert_eq!(late.current(), session.auth_state().current());
    assert_eq!(user_of(&session).as_deref(), Some(USER));
}

#[test]
fn a_change_reaches_a_waiting_subscriber() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    let mut watch = session.auth_state();
    world.sign_in(&session).expect("setup");
    let seen = gatuno_testkit::block_on(async move { watch.changed().await }).expect("setup");
    let state = seen.ok_or("closed").expect("setup");
    assert_eq!(state, session.auth_state().current());
}

#[test]
fn a_malformed_token_is_signed_out() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    for bad in ["", "abc", "a.b.c", "a.b.c.d", "e30.e30.sig"] {
        session
            .store_rotated(world.credentials(bad))
            .expect("setup");
        assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    }
    assert_eq!(
        world.restart().expect("setup").auth_state().current(),
        AuthState::SignedOut
    );
}

#[test]
fn credentials_are_handed_out_only_for_their_origin() {
    let world = world().expect("setup");
    let session = world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    session.store_cookies(world.jar()).expect("setup");
    let wrong = ServerOrigin::new("https://evil.example").expect("setup");
    assert!(session.access_token_for(&wrong).is_none());
    assert!(session.refresh_token_for(&wrong).is_none());
    assert!(session.cookies_for(&wrong).is_none());
    assert!(session.refresh_token_for(&world.origin).is_some());
}

#[test]
fn detach_takes_the_tokens_clears_the_store_and_bumps_the_generation() {
    let world = world().expect("setup");
    let session = world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    session.store_cookies(world.jar()).expect("setup");
    let before = session.scope();
    let detached = session.detach();
    let held = detached.credentials().ok_or("tokens").expect("setup");
    assert_eq!(held.refresh().expose(), "refresh");
    assert_eq!(detached.cleared(), Ok(()));
    assert_eq!(world.entries(), 0);
    assert!(!before.is_current(&session.scope()));
}

#[test]
fn after_detach_the_session_is_signed_out_and_holds_nothing() {
    let world = world().expect("setup");
    let session = world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    let before = session.scope();
    assert_eq!(before.user_id().map(UserId::as_str), Some(USER));
    session.detach();
    assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    assert!(session.access_token_for(&world.origin).is_none());
    assert!(session.scope().generation() > before.generation());
    assert!(session.detach().credentials().is_none());
}

#[test]
fn detach_reports_a_clear_that_failed_and_a_second_try_clears() {
    let world = world().expect("setup");
    let session = world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    world.store.fail_next_calls_transient(Owner::Session, 1);
    let failed = SessionError::Store(SecretStoreError::Transient);
    assert_eq!(session.detach().cleared(), Err(failed));
    assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    assert_eq!(session.detach().cleared(), Ok(()));
    assert_eq!(world.entries(), 0);
}

#[test]
fn an_invalidation_at_start_ends_the_session_cleanly() {
    let world = world().expect("setup");
    world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    world.store.invalidate(Owner::Session);
    let session = world.restart().expect("setup");
    assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    assert_eq!(world.entries(), 0);
    assert_eq!(world.sign_in(&session), Ok(()));
}

#[test]
fn an_invalidation_during_a_write_signs_out_and_leaves_nothing_half_written() {
    let world = world().expect("setup");
    let session = world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    let before = session.scope().generation();
    world.store.invalidate(Owner::Session);
    let invalidated = SessionError::Store(SecretStoreError::Invalidated);
    assert_eq!(world.sign_in(&session), Err(invalidated));
    assert_eq!(session.auth_state().current(), AuthState::SignedOut);
    assert!(session.access_token_for(&world.origin).is_none());
    assert_eq!(world.entries(), 0);
    assert!(session.scope().generation() > before);
    assert_eq!(session.saved_sign_ins().current(), 0);
}

#[test]
fn a_transient_read_error_at_start_fails_without_clearing_anything() {
    let world = world().expect("setup");
    world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup");
    world.store.fail_next_calls_transient(Owner::Session, 1);
    let failed = world
        .restart()
        .err()
        .ok_or("expected an error")
        .expect("setup");
    assert_eq!(failed, SessionError::Store(SecretStoreError::Transient));
    assert_eq!(world.entries(), 1);
    assert_eq!(
        user_of(&world.restart().expect("setup")).as_deref(),
        Some(USER)
    );
}

#[test]
fn a_refused_write_returns_an_error_and_leaves_the_saved_count_unchanged() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    world.store.fail_next_writes(Owner::Session, 1);
    let refused = SessionError::Store(SecretStoreError::Transient);
    assert_eq!(world.sign_in(&session), Err(refused));
    assert_eq!(session.saved_sign_ins().current(), 0);
    assert_eq!(world.entries(), 0);
}

#[test]
fn tokens_that_were_not_written_stay_in_memory_and_the_next_store_call_writes_them() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    world.store.fail_next_writes(Owner::Session, 1);
    assert!(world.sign_in(&session).is_err());
    assert_eq!(user_of(&session).as_deref(), Some(USER));
    assert!(session.access_token_for(&world.origin).is_some());
    session.store_cookies(world.jar()).expect("setup");
    assert_eq!(world.entries(), 2);
    assert_eq!(session.saved_sign_ins().current(), 0);
}

#[test]
fn a_saved_sign_in_reports_saved_and_the_count_rises_by_one() {
    let world = world().expect("setup");
    let session = world.session(&TestAuth::SignedOut).expect("setup");
    assert_eq!(world.sign_in(&session), Ok(()));
    assert_eq!(session.saved_sign_ins().current(), 1);
    assert_eq!(world.entries(), 1);
    session
        .store_rotated(world.credentials("a"))
        .expect("setup");
    assert_eq!(session.saved_sign_ins().current(), 1);
}

#[test]
fn another_user_changes_the_scope_user() {
    let world = world().expect("setup");
    let first = world
        .session(&signed_in(USER, 10).expect("setup"))
        .expect("setup")
        .scope();
    world
        .session(&signed_in(OTHER, 10).expect("setup"))
        .expect("setup");
    assert_ne!(
        first.user_id(),
        world.restart().expect("setup").scope().user_id()
    );
}

#[test]
fn tokens_do_not_print() {
    let text = format!("{:?}", Token::new("secret-value"));
    assert!(!text.contains("secret-value"));
}

#[test]
fn a_sign_in_is_stored_only_for_the_session_it_was_asked_under() {
    let world = world().expect("world");
    let session = world.session(&TestAuth::SignedOut).expect("session");
    let asked_under = session.scope();
    session.detach();
    let late = session.store_sign_in_for(&asked_under, world.credentials(SIGNED_IN_TOKEN));
    assert_eq!(late, Err(SignInError::Superseded));
    assert_eq!(user_of(&session), None);
    let now = session.scope();
    let stored = session.store_sign_in_for(&now, world.credentials(SIGNED_IN_TOKEN));
    assert_eq!(stored, Ok(()));
    // The first of two sign-ins that were asked under the same session won.
    let second = session.store_sign_in_for(&now, world.credentials(SIGNED_IN_TOKEN));
    assert_eq!(second, Err(SignInError::Superseded));
    assert_eq!(user_of(&session).as_deref(), Some(USER));
    assert_eq!(session.saved_sign_ins().current(), 1);
}

#[test]
fn a_sign_in_whose_token_names_no_user_changes_nothing() {
    let world = world().expect("world");
    let auth = signed_in(USER, 100).expect("auth");
    let session = world.session(&auth).expect("session");
    let result = session.store_sign_in_for(&session.scope(), world.credentials("a.b.c"));
    assert_eq!(result, Err(SignInError::NoIdentity));
    assert_eq!(user_of(&session).as_deref(), Some(USER));
}

#[test]
fn the_same_user_can_sign_in_twice_under_one_scope() {
    let world = world().expect("world");
    let auth = signed_in(USER, 100).expect("auth");
    let session = world.session(&auth).expect("session");
    let scope = session.scope();
    for count in 1..=2 {
        let again = world.credentials(SIGNED_IN_TOKEN);
        assert_eq!(session.store_sign_in_for(&scope, again), Ok(()));
        assert_eq!(session.saved_sign_ins().current(), count);
    }
}
