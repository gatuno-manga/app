//! The client's TLS trust with a test root (#562): the `HttpsListener` and the `TestCa` of the
//! testkit, real sockets. Compiled only with the `test-roots` feature; `just rust-test` runs it.
#![cfg(feature = "test-roots")]

use std::error::Error;
use std::future::Future;
use std::sync::Arc;

use gatuno_core::{ErrorCode, ServerOrigin, UserId};
use gatuno_http::{Config, Http, HttpError};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::{
    FakeSecretStore, HttpsListener, ReceivedRequest, Refusal, ScriptedResponse, TestCa, block_on,
};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
/// The name the client connects under: it resolves to loopback everywhere.
const HOST: &str = "localhost";

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on(future)?)
}

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}

/// A listener whose certificate `authority` issued for `name`, answering `/books` with a body.
async fn listener(authority: &TestCa, name: &str) -> Result<HttpsListener, Box<dyn Error>> {
    Ok(
        HttpsListener::start(authority, name, |request| match request.path.as_str() {
            "/books" => ScriptedResponse::new(200, "[]"),
            _ => ScriptedResponse::new(404, ""),
        })
        .await?,
    )
}

/// What a signed-in client of `https://localhost:<port>` is built from.
fn try_config(port: u16) -> Result<Config, Box<dyn Error>> {
    let origin = ServerOrigin::new(&format!("https://{HOST}:{port}"))?;
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let session =
        Session::with_auth_state(Arc::new(FakeSecretStore::new()), origin.clone(), &auth)?;
    Ok(Config::new(
        Arc::new(session),
        Some(origin.into()),
        "device-1",
    ))
}

/// A signed-in client of `server`, reached as `https://localhost:<port>`, that trusts `roots`
/// beside the platform's.
fn try_client(server: &HttpsListener, roots: &[&str]) -> Result<Http, Box<dyn Error>> {
    let config = try_config(server.addr().port())?;
    Ok(Http::build_with_roots(config, roots)?)
}

/// What both ends saw of a `GET /books` the client refused.
#[derive(Debug, PartialEq, Eq)]
struct Refused {
    /// What the client reported, `None` for an answer.
    failure: Option<HttpError>,
    /// Why the listener's handshake did not complete: the alert the client answered the
    /// certificate with. It shows that the client reached the listener and refused its
    /// certificate for that reason, and not that the verifier failed some other way.
    alert: Option<Refusal>,
    /// The requests that passed the handshake.
    received: Vec<ReceivedRequest>,
}

async fn refused(server: &HttpsListener, roots: &[&str]) -> Result<Refused, Box<dyn Error>> {
    let http = try_client(server, roots)?;
    let failure = http.get("/books").send().await.err();
    Ok(Refused {
        failure,
        alert: server.refusal().await,
        received: server.received(),
    })
}

const fn refused_as(alert: Refusal) -> Refused {
    Refused {
        failure: Some(HttpError::Tls),
        alert: Some(alert),
        received: Vec::new(),
    }
}

fn books(server: &HttpsListener) -> Vec<ReceivedRequest> {
    let mut seen = server.received();
    seen.retain(|request| request.path == "/books");
    seen
}

#[test]
fn a_certificate_of_a_trusted_root_for_the_host_is_accepted() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = listener(&authority, HOST).await.expect("listener");
        let http = try_client(&server, &[server.ca_pem()]).expect("client");
        let reply = http.get("/books").send().await.expect("accepted");
        assert_eq!(reply.status(), 200);
        assert_eq!(reply.body().as_ref(), b"[]");
        assert_eq!(books(&server).len(), 1);
    });
}

/// `CERT-G1`: the root is trusted and the certificate is valid, but for another name.
#[test]
fn a_certificate_for_another_hostname_is_refused() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = listener(&authority, "elsewhere.test")
            .await
            .expect("listener");
        let seen = refused(&server, &[server.ca_pem()]).await.expect("setup");
        assert_eq!(seen, refused_as(Refusal::BadCertificate));
        assert_eq!(seen.failure.map(HttpError::code), Some(ErrorCode::Tls));
    });
}

/// The same mismatch for an address: a certificate for `127.0.0.1` does not cover `localhost`.
#[test]
fn a_certificate_for_the_address_does_not_cover_the_name() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = listener(&authority, "127.0.0.1").await.expect("listener");
        let seen = refused(&server, &[server.ca_pem()]).await.expect("setup");
        assert_eq!(seen, refused_as(Refusal::BadCertificate));
    });
}

#[test]
fn a_certificate_of_an_unknown_root_is_refused_with_the_tls_error() {
    run!(async {
        let (authority, other) = (
            TestCa::generate().expect("authority"),
            TestCa::generate().expect("other authority"),
        );
        let server = listener(&authority, HOST).await.expect("listener");
        let seen = refused(&server, &[other.ca_pem()]).await.expect("setup");
        assert_eq!(seen, refused_as(Refusal::UnknownIssuer));
        assert_eq!(seen.failure.map(HttpError::code), Some(ErrorCode::Tls));
    });
}

/// With no test root the constructor is the platform verifier alone, which knows no test CA:
/// the client takes the certificate and answers `unknown_ca`.
#[test]
fn without_a_root_the_test_ca_is_unknown() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = listener(&authority, HOST).await.expect("listener");
        let seen = refused(&server, &[]).await.expect("setup");
        assert_eq!(seen, refused_as(Refusal::UnknownIssuer));
    });
}

fn try_build(roots: &[&str]) -> Result<Http, Box<dyn Error>> {
    Ok(Http::build_with_roots(try_config(443)?, roots)?)
}

/// No listener: a refused root fails the build before anything connects.
#[test]
fn a_root_that_is_not_one_certificate_fails_the_build() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let twice = format!("{0}{0}", authority.ca_pem());
        assert!(try_build(&["not a certificate"]).is_err());
        assert!(try_build(&[&twice]).is_err());
        assert!(try_build(&[authority.ca_pem()]).is_ok());
    });
}
