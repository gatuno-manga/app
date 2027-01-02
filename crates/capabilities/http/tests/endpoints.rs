//! The endpoint constants against the routes the mock server of the tests knows (#977).

#![cfg(test)]

use gatuno_http::endpoint;
use gatuno_testkit::api_methods;

/// Each endpoint with the method the app calls it with. `CHAPTERS` and `S3_PREFIX` are only the
/// start of a path.
const CALLS: [(&str, &str); 24] = [
    ("GET", endpoint::HEALTH_LIVENESS),
    ("POST", endpoint::SIGN_IN),
    ("POST", endpoint::SIGN_UP),
    ("POST", endpoint::AUTH_REFRESH),
    ("GET", endpoint::LOGOUT),
    ("POST", endpoint::MFA_VERIFY_LOGIN),
    ("GET", endpoint::MFA_STATUS),
    ("POST", endpoint::MFA_TOTP_SETUP),
    ("POST", endpoint::MFA_TOTP_VERIFY_SETUP),
    ("POST", endpoint::MFA_TOTP_DISABLE),
    ("GET", endpoint::BOOKS),
    ("GET", endpoint::TAGS),
    ("GET", endpoint::AUTHORS),
    ("POST", endpoint::CHAPTERS_BATCH_READ),
    ("POST", endpoint::CHAPTERS_BATCH_DATA),
    ("GET", endpoint::USERS_ME),
    ("PATCH", endpoint::USERS_ME_AVATAR),
    ("PATCH", endpoint::USERS_ME_BANNER),
    ("POST", endpoint::READING_PROGRESS),
    ("POST", endpoint::READING_PROGRESS_SYNC),
    ("POST", endpoint::SYNC_UNIFIED),
    ("POST", endpoint::BOOK_REQUESTS),
    ("GET", endpoint::BOOK_REQUESTS_ME),
    ("POST", endpoint::GRAPHQL),
];

#[test]
fn the_mock_server_knows_every_endpoint_and_its_method() {
    let known = |(method, path): &(&str, &str)| api_methods(path).contains(method);
    let unknown: Vec<_> = CALLS.iter().filter(|call| !known(call)).collect();
    assert!(unknown.is_empty(), "{unknown:?}");
}
