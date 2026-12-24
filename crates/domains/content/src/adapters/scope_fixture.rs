//! What the unit tests of the two caches share: a store with the crate's migrations and a
//! signed-out session over a secret store with nothing in it.

use std::sync::Arc;

use gatuno_core::ServerAddress;
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError, Session, TestAuth};
use gatuno_store::{Database, MigrationSet, Tier};

use super::cache::MIGRATIONS;

/// A secret store with nothing in it.
#[derive(Debug)]
struct Empty;

impl SecretStore for Empty {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

/// An in-memory store with the set of the crate, and a session.
pub(super) fn parts() -> (Arc<Database>, Arc<Session>) {
    let set = MigrationSet::new("gatuno-content", Tier::Domain, MIGRATIONS);
    let database = Arc::new(Database::open_in_memory(&[set]).expect("store"));
    let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
    let origin = address.origin().clone();
    let session = Session::with_auth_state(Arc::new(Empty), origin, &TestAuth::SignedOut);
    (database, Arc::new(session.expect("session")))
}
