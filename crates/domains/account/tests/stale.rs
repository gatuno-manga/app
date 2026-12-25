//! The repository refuses to cache an answer for a scope the session has left, so nothing of
//! an older session stays in the store (`USER-C6`).

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_account::CacheError;
use gatuno_account::adapters::ServerProfiles;
use gatuno_account::domain::{ProfileRepository, Stored};
use gatuno_core::RequestScope;
use gatuno_testkit::block_on;

use common::{
    ANA, ANA_TOKEN, AVATAR_URL, PROFILE, ana_json, get, parts, rows, serve, server, sign_in, store,
    taken,
};

type Rows = Vec<(String, Option<String>)>;

/// The rows after a fetch, what storing its answer for the scope it started in answers, and
/// the rows then. `leave` runs between reading the scope and the two calls.
async fn under(
    leave: fn(&gatuno_session::Session, &str),
) -> (Rows, Result<Stored, CacheError>, Rows) {
    let api = server().await;
    serve(&api, get(PROFILE), taken(&ana_json())).await;
    let (session, http) = parts(&api.uri(), Some(ANA_TOKEN));
    let database = store();
    let profiles = ServerProfiles::new(http, database.clone(), session.clone());
    let scope: RequestScope = session.scope();
    leave(&session, &api.uri());
    let fetched = profiles.refresh(&scope).await.expect("fetched");
    let after_fetch = rows(&database);
    let stored = profiles.store(&scope, &fetched.profile);
    (after_fetch, stored, rows(&database))
}

fn stay(_session: &gatuno_session::Session, _server: &str) {}

/// The same user signs out and in again: the same id, another generation.
fn sign_out_and_in(session: &gatuno_session::Session, server: &str) {
    drop(session.detach());
    sign_in(session, server, ANA_TOKEN);
}

#[test]
fn an_answer_for_the_scope_of_the_session_is_cached_when_it_is_stored() {
    let row = vec![(ANA.to_owned(), Some(AVATAR_URL.to_owned()))];
    let seen = block_on(under(stay)).expect("runtime");
    assert_eq!(seen, (Vec::new(), Ok(Stored::Written), row));
}

#[test]
fn an_answer_for_an_older_generation_of_the_same_user_is_not_cached() {
    let seen = block_on(under(sign_out_and_in)).expect("runtime");
    assert_eq!(seen, (Vec::new(), Ok(Stored::Stale), Vec::new()));
}
