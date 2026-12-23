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
    FakeSecretStore, FixedReplyListener, HttpsListener, ReceivedRequest, Refusal, ScriptedResponse,
    TestCa, Validity, block_on,
};
use rustls::{AlertDescription, Error as TlsError};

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

fn answer(request: &ReceivedRequest) -> ScriptedResponse {
    match request.path.as_str() {
        "/books" => ScriptedResponse::new(200, "[]"),
        _ => ScriptedResponse::new(404, ""),
    }
}

/// A listener whose certificate `authority` issued for `name`, answering `/books` with a body.
async fn listener(authority: &TestCa, name: &str) -> Result<HttpsListener, Box<dyn Error>> {
    Ok(HttpsListener::start(authority, name, answer).await?)
}

/// The same for [`HOST`], with a certificate outside its validity period.
async fn dated(authority: &TestCa, validity: Validity) -> Result<HttpsListener, Box<dyn Error>> {
    Ok(HttpsListener::start_dated(authority, (HOST, validity), answer).await?)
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

/// The root is trusted and the name is right, but the certificate ended in 2001. rustls
/// answers a certificate outside its validity period with `certificate_expired`.
#[test]
fn an_expired_certificate_is_refused() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = dated(&authority, Validity::Expired)
            .await
            .expect("listener");
        let seen = refused(&server, &[server.ca_pem()]).await.expect("setup");
        assert_eq!(seen, refused_as(Refusal::OutsideValidity));
        assert_eq!(seen.failure.map(HttpError::code), Some(ErrorCode::Tls));
    });
}

/// The same for a certificate that starts in the year 4000.
#[test]
fn a_certificate_that_is_not_valid_yet_is_refused() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = dated(&authority, Validity::NotYetValid)
            .await
            .expect("listener");
        let seen = refused(&server, &[server.ca_pem()]).await.expect("setup");
        assert_eq!(seen, refused_as(Refusal::OutsideValidity));
        assert_eq!(seen.failure.map(HttpError::code), Some(ErrorCode::Tls));
    });
}

/// A fatal TLS alert as one record on the wire: type alert, version 1.2, two bytes, level
/// fatal, then the description.
fn fatal_alert(description: AlertDescription) -> [u8; 7] {
    [0x15, 0x03, 0x03, 0x00, 0x02, 0x02, description.into()]
}

/// The first byte of a TLS record that carries a handshake message, as a `ClientHello` does.
const HANDSHAKE_RECORD: u8 = 0x16;

/// What both ends saw of a `GET /books` to a server that answers the first bytes of the
/// handshake with fixed bytes and closes.
#[derive(Debug, PartialEq, Eq)]
struct Answered {
    /// What the client reported, `None` for an answer.
    failure: Option<HttpError>,
    /// The first byte the client sent on the connection that got the whole reply. It shows
    /// that the client reached the listener and began a TLS handshake there, so the failure is
    /// the one the reply causes and not a connection that never opened.
    began_with: Option<u8>,
}

async fn answered_with(reply: &[u8]) -> Result<Answered, Box<dyn Error>> {
    let server = FixedReplyListener::start(reply).await?;
    let http = Http::build_with_roots(try_config(server.addr().port())?, &[])?;
    let failure = http.get("/books").send().await.err();
    let heard = server.answered().await;
    Ok(Answered {
        failure,
        began_with: heard.and_then(|bytes| bytes.first().copied()),
    })
}

const fn offline_after_a_handshake_began() -> Answered {
    Answered {
        failure: Some(HttpError::Offline),
        began_with: Some(HANDSHAKE_RECORD),
    }
}

/// The server ends the handshake with an alert that names a certificate. The client refused
/// nothing: no certificate reached it. rustls words the failure "received fatal alert:
/// `BadCertificate`", which a match on the word "certificate" took for a refusal; the first
/// assertion pins that wording, so the test keeps standing for a failure that names one.
#[test]
fn an_alert_of_the_server_that_names_a_certificate_is_not_a_refused_certificate() {
    run!(async {
        let alert = AlertDescription::BadCertificate;
        let worded = TlsError::AlertReceived(alert).to_string();
        assert!(
            worded.to_ascii_lowercase().contains("certificate"),
            "{worded}"
        );
        let seen = answered_with(&fatal_alert(alert)).await.expect("setup");
        assert_eq!(seen, offline_after_a_handshake_began());
    });
}

#[test]
fn a_server_without_a_common_tls_version_is_offline() {
    run!(async {
        let reply = fatal_alert(AlertDescription::ProtocolVersion);
        let seen = answered_with(&reply).await.expect("setup");
        assert_eq!(seen, offline_after_a_handshake_began());
    });
}

/// A server of plain HTTP at an `https` address: its answer is not a TLS record.
#[test]
fn a_plain_http_server_at_an_https_address_is_offline() {
    run!(async {
        let reply = b"HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\n\r\n";
        let seen = answered_with(reply).await.expect("setup");
        assert_eq!(seen, offline_after_a_handshake_began());
    });
}

/// A server of TLS 1.3 that demands a client certificate; the app has none. The handshake
/// completes for the client, so the connection opened, and the `certificate_required` alert
/// of the server reaches it when it reads the answer: a broken connection, not a refused
/// certificate and not a server that cannot be reached. No error code says "this server
/// wants a client certificate".
#[test]
fn a_server_that_demands_a_client_certificate_breaks_the_connection_after_it_opened() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = HttpsListener::start_demanding_client_certificate(&authority, HOST, answer)
            .await
            .expect("listener");
        let seen = refused(&server, &[server.ca_pem()]).await.expect("setup");
        assert_eq!(seen.failure, Some(HttpError::Transient));
        assert_eq!(seen.alert, Some(Refusal::NoClientCertificate));
        assert_eq!(seen.received, Vec::new());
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
