//! Trust without the `test-roots` feature (#562): the client is the platform verifier alone, and
//! the constructor that takes root certificates does not exist. Runs in the plain
//! `cargo test --workspace`, where the feature is off.

use std::error::Error;
use std::sync::Arc;

use gatuno_core::{ErrorCode, ServerOrigin, UserId};
use gatuno_http::{Config, Http, HttpError};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::{
    FakeSecretStore, HttpsListener, ReceivedRequest, Refusal, ScriptedResponse, TestCa, block_on,
};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";

/// A signed-in client of `server`, built the way the release build builds it.
fn try_client(server: &HttpsListener) -> Result<Http, Box<dyn Error>> {
    let origin = ServerOrigin::new(&server.uri())?;
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let session =
        Session::with_auth_state(Arc::new(FakeSecretStore::new()), origin.clone(), &auth)?;
    Ok(Http::build(Config::new(
        Arc::new(session),
        Some(origin.into()),
        "device-1",
    ))?)
}

fn books(_: &ReceivedRequest) -> ScriptedResponse {
    ScriptedResponse::new(200, "[]")
}

/// What both ends saw of one request.
#[derive(Debug)]
struct Seen {
    failure: Option<HttpError>,
    alert: Option<Refusal>,
    received: Vec<ReceivedRequest>,
}

/// A request to a listener with a certificate of a fresh test CA, valid for the name the client
/// uses.
async fn refusal() -> Result<Seen, Box<dyn Error>> {
    let authority = TestCa::generate()?;
    let server = HttpsListener::start(&authority, "localhost", books).await?;
    let http = try_client(&server)?;
    let failure = http.get("/books").send().await.err();
    Ok(Seen {
        failure,
        alert: server.refusal().await,
        received: server.received(),
    })
}

/// The listener saw the client take the certificate and answer `unknown_ca`: the refusal is for
/// the issuer, by a verifier that started with the roots of the platform.
#[test]
fn the_plain_client_refuses_a_certificate_of_the_test_ca() {
    let seen = block_on(refusal()).expect("runtime").expect("setup");
    assert_eq!(seen.failure, Some(HttpError::Tls));
    assert_eq!(seen.failure.map(HttpError::code), Some(ErrorCode::Tls));
    assert_eq!(seen.alert, Some(Refusal::UnknownIssuer));
    assert_eq!(seen.received, Vec::new(), "nothing passes the handshake");
}

/// A compile-level check that the constructor taking root certificates is not compiled without
/// the feature. An inherent function wins over a trait function of the same name, so if
/// `Http::build_with_roots` existed here, the call below would resolve to it and not compile
/// (it takes a configuration and the roots).
#[cfg(not(feature = "test-roots"))]
mod without_the_feature {
    use gatuno_http::Http;

    trait Fallback {
        fn build_with_roots() -> &'static str {
            "not compiled"
        }
    }

    impl Fallback for Http {}

    #[test]
    fn the_constructor_that_takes_roots_is_not_compiled() {
        assert_eq!(Http::build_with_roots(), "not compiled");
    }
}
