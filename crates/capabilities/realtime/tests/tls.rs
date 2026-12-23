//! The client over TLS with a test root (#378): the TLS `MqttBroker`, the `HttpsListener` and
//! the `TestCa` of the testkit, real sockets. Compiled only with the `test-roots` feature;
//! `just rust-test` runs it.
#![cfg(feature = "test-roots")]

use std::error::Error;
use std::future::Future;
use std::time::Duration;

use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_realtime::{Broker, Config, ConnectOutcome, Realtime, Security};
use gatuno_testkit::{
    HttpsListener, MqttBroker, Refusal, ScriptedResponse, TestCa, block_on, signed_in_session,
};
use rumqttc::{AsyncClient, Event, MqttOptions, Packet, QoS, Transport};
use tokio::time::timeout;

type Failure = Box<dyn Error + Send + Sync>;

const TOPIC: &str = "users/123e4567-e89b-12d3-a456-426614174000/reading-progress";
/// The name the client connects under: it resolves to loopback everywhere, and the certificate
/// of the test broker covers it.
const SERVER: &str = "https://localhost";
/// A guard against a hang, never a wait the test relies on.
const STEP: Duration = Duration::from_secs(10);

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    Ok(block_on(future)?)
}

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}

async fn soon<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    Ok(timeout(STEP, future).await?)
}

const fn tls(port: u16) -> Broker {
    Broker::Advertised {
        port,
        security: Security::Tls,
    }
}

fn try_config() -> Result<Config, Failure> {
    let session = signed_in_session(&ServerOrigin::new(SERVER)?)?;
    Ok(Config::new(
        session,
        Some(ServerAddress::new(SERVER)?),
        "device-1",
    ))
}

/// A signed-in client of `SERVER` that trusts `roots` beside the platform's.
fn try_client(roots: &[&str]) -> Result<Realtime, Failure> {
    Ok(Realtime::build_with_roots(try_config()?, roots)?)
}

async fn outcome_with(client: &Realtime, port: u16) -> Result<ConnectOutcome, Failure> {
    soon(client.connect_once(tls(port))).await
}

fn text(payload: &[u8]) -> Option<String> {
    String::from_utf8(payload.to_vec()).ok()
}

/// Publishes one message as another client of the TLS broker and waits for the broker's
/// acknowledgement.
#[expect(
    clippy::disallowed_methods,
    reason = "the publisher of the test trusts the CA of the fixture and nothing else"
)]
async fn publish(broker: &MqttBroker, payload: &str) -> Result<(), Failure> {
    let authority = broker.ca_pem().ok_or("a plain broker")?;
    let mut options = MqttOptions::new("publisher", "localhost", broker.addr().port());
    options.set_keep_alive(Duration::from_secs(5));
    options.set_transport(Transport::tls(authority.as_bytes().to_vec(), None, None));
    let (client, mut eventloop) = AsyncClient::new(options, 10);
    client
        .publish(TOPIC, QoS::AtLeastOnce, false, payload)
        .await?;
    while !matches!(
        soon(eventloop.poll()).await??,
        Event::Incoming(Packet::PubAck(_))
    ) {}
    Ok(())
}

/// A TLS listener whose certificate `authority` issued for `name`. It only shows why a
/// handshake did not complete; nothing reaches its script.
async fn listener(authority: &TestCa, name: &str) -> Result<HttpsListener, Failure> {
    Ok(HttpsListener::start(authority, name, |_request| ScriptedResponse::new(404, "")).await?)
}

#[test]
fn it_connects_over_tls_and_receives_the_reading_progress() {
    let broker = MqttBroker::start_tls().expect("broker");
    run!(async {
        let authority = broker.ca_pem().expect("tls broker exposes its ca");
        let client = try_client(&[authority]).expect("client");
        let outcome = outcome_with(&client, broker.addr().port())
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::Connected);
        let mut stream = soon(client.subscribe(TOPIC, text))
            .await
            .expect("in time")
            .expect("subscription");
        publish(&broker, "page 12").await.expect("published");
        let next = soon(stream.next()).await.expect("in time");
        assert_eq!(next.as_deref(), Some("page 12"));
    });
}

#[test]
fn a_broker_certificate_of_an_untrusted_root_is_a_tls_failure() {
    let broker = MqttBroker::start_tls().expect("broker");
    run!(async {
        let other = TestCa::generate().expect("other authority");
        let client = try_client(&[other.ca_pem()]).expect("client");
        let outcome = outcome_with(&client, broker.addr().port())
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::TlsFailed);
    });
}

/// The constructor of the release build: the platform verifier alone, which knows no test CA.
#[test]
fn the_platform_verifier_alone_does_not_trust_the_test_broker() {
    let broker = MqttBroker::start_tls().expect("broker");
    run!(async {
        let client = Realtime::build(try_config().expect("config")).expect("client");
        let outcome = outcome_with(&client, broker.addr().port())
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::TlsFailed);
        let rootless = try_client(&[]).expect("client");
        let outcome = outcome_with(&rootless, broker.addr().port())
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::TlsFailed);
    });
}

/// The alert the listener got shows that the client reached it and refused its certificate
/// because the issuer is unknown, and not that the handshake failed some other way.
#[test]
fn an_unknown_root_is_refused_by_the_verifier() {
    run!(async {
        let (authority, other) = (
            TestCa::generate().expect("authority"),
            TestCa::generate().expect("other authority"),
        );
        let server = listener(&authority, "localhost").await.expect("listener");
        let client = try_client(&[other.ca_pem()]).expect("client");
        let outcome = outcome_with(&client, server.addr().port())
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::TlsFailed);
        assert_eq!(server.refusal().await, Some(Refusal::UnknownIssuer));
    });
}

/// The hostname check runs: the root is trusted and the certificate is valid, for another name.
#[test]
fn a_certificate_for_another_hostname_is_a_tls_failure() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let server = listener(&authority, "elsewhere.test")
            .await
            .expect("listener");
        let client = try_client(&[server.ca_pem()]).expect("client");
        let outcome = outcome_with(&client, server.addr().port())
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::TlsFailed);
        assert_eq!(server.refusal().await, Some(Refusal::BadCertificate));
    });
}

/// No listener: a refused root fails the build before anything connects.
#[test]
fn a_root_that_is_not_one_certificate_fails_the_build() {
    run!(async {
        let authority = TestCa::generate().expect("authority");
        let twice = format!("{0}{0}", authority.ca_pem());
        assert!(try_client(&["not a certificate"]).is_err());
        assert!(try_client(&[&twice]).is_err());
        assert!(try_client(&[authority.ca_pem()]).is_ok());
    });
}
