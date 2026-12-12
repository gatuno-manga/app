//! The secret-store contract, checked on the scripted fake (#383).

use gatuno_session::{
    InvalidSecretName, Owner, Secret, SecretId, SecretName, SecretStore, SecretStoreError,
};
use gatuno_testkit::FakeSecretStore;

fn address(owner: Owner, raw: &str) -> Result<SecretId, InvalidSecretName> {
    SecretName::new(raw).map(|name| SecretId::new(owner, name))
}

fn text(raw: &str) -> Secret {
    Secret::new(raw.as_bytes().to_vec())
}

fn get(store: &FakeSecretStore, entry: &SecretId) -> Result<Option<Vec<u8>>, SecretStoreError> {
    store
        .read(entry)
        .map(|found| found.map(|value| value.expose().to_vec()))
}

fn bytes(raw: &str) -> Vec<u8> {
    raw.as_bytes().to_vec()
}

#[test]
fn a_missing_entry_reads_as_none() {
    let store = FakeSecretStore::new();
    assert_eq!(
        get(&store, &address(Owner::Session, "token").expect("name")),
        Ok(None)
    );
}

#[test]
fn a_written_entry_reads_back_and_a_delete_removes_it() {
    let store = FakeSecretStore::new();
    let token = address(Owner::Session, "token").expect("name");
    assert_eq!(store.write(&token, &text("abc")), Ok(()));
    assert_eq!(get(&store, &token), Ok(Some(bytes("abc"))));
    assert_eq!(store.delete(&token), Ok(()));
    assert_eq!(get(&store, &token), Ok(None));
}

#[test]
fn clearing_one_owner_keeps_the_other() {
    let store = FakeSecretStore::new();
    let token = address(Owner::Session, "token").expect("name");
    let lock = address(Owner::Preferences, "lock").expect("name");
    assert_eq!(store.write(&token, &text("abc")), Ok(()));
    assert_eq!(store.write(&lock, &text("on")), Ok(()));
    assert_eq!(store.clear_owner(Owner::Session), Ok(()));
    assert_eq!(get(&store, &token), Ok(None));
    assert_eq!(get(&store, &lock), Ok(Some(bytes("on"))));
}

#[test]
fn a_scripted_transient_error_fails_the_next_calls_only_and_keeps_the_state() {
    let store = FakeSecretStore::new();
    let token = address(Owner::Session, "token").expect("name");
    assert_eq!(store.write(&token, &text("abc")), Ok(()));
    store.fail_next_calls_transient(Owner::Session, 2);
    assert_eq!(get(&store, &token), Err(SecretStoreError::Transient));
    assert_eq!(store.delete(&token), Err(SecretStoreError::Transient));
    assert_eq!(get(&store, &token), Ok(Some(bytes("abc"))));
}

#[test]
fn a_transient_error_of_one_owner_does_not_touch_the_other() {
    let store = FakeSecretStore::new();
    store.fail_next_calls_transient(Owner::Session, 1);
    assert_eq!(
        get(&store, &address(Owner::Preferences, "lock").expect("name")),
        Ok(None)
    );
}

#[test]
fn an_invalidated_key_fails_every_call_until_the_owner_is_cleared_then_writes_again() {
    let store = FakeSecretStore::new();
    let token = address(Owner::Session, "token").expect("name");
    assert_eq!(store.write(&token, &text("abc")), Ok(()));
    store.invalidate(Owner::Session);
    assert_eq!(get(&store, &token), Err(SecretStoreError::Invalidated));
    assert_eq!(
        store.write(&token, &text("new")),
        Err(SecretStoreError::Invalidated)
    );
    assert_eq!(store.clear_owner(Owner::Session), Ok(()));
    assert_eq!(store.write(&token, &text("new")), Ok(()));
    assert_eq!(get(&store, &token), Ok(Some(bytes("new"))));
}

#[test]
fn a_failed_write_keeps_the_previous_value() {
    let store = FakeSecretStore::new();
    let token = address(Owner::Session, "token").expect("name");
    assert_eq!(store.write(&token, &text("old")), Ok(()));
    store.fail_next_writes(Owner::Session, 1);
    assert_eq!(
        store.write(&token, &text("new")),
        Err(SecretStoreError::Transient)
    );
    assert_eq!(get(&store, &token), Ok(Some(bytes("old"))));
    assert_eq!(store.write(&token, &text("new")), Ok(()));
}
