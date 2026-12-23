//! Sample: publish and subscribe through `MqttBroker`, plain and over TLS.
//!
//! Scenarios return what they observed and the `#[test]` functions assert on
//! it: the workspace lints forbid `panic` (and so `assert!`) in functions that
//! return `Result`.

use std::time::Duration;

use gatuno_testkit::{MqttBroker, TestCa, block_on};
use rumqttc::{AsyncClient, Event, EventLoop, Incoming, MqttOptions, QoS, Transport};
use tokio::time::timeout;

type Failure = Box<dyn std::error::Error>;

const TOPIC: &str = "gatuno/test";
const STEP: Duration = Duration::from_secs(5);

fn options(broker: &MqttBroker, transport: Transport) -> MqttOptions {
    let addr = broker.addr();
    let mut options = MqttOptions::new("gatuno-test", addr.ip().to_string(), addr.port());
    options.set_transport(transport);
    options.set_keep_alive(Duration::from_secs(5));
    options
}

#[expect(
    clippy::disallowed_methods,
    reason = "a sample client of the test broker: it trusts the CA of the fixture and nothing else"
)]
fn trusting(ca_pem: &str) -> Transport {
    Transport::tls(ca_pem.as_bytes().to_vec(), None, None)
}

/// Polls until the broker acknowledges the subscription.
async fn await_suback(eventloop: &mut EventLoop) -> Result<(), Failure> {
    while !matches!(
        timeout(STEP, eventloop.poll()).await??,
        Event::Incoming(Incoming::SubAck(_))
    ) {}
    Ok(())
}

fn payload_of(event: Event) -> Option<Vec<u8>> {
    match event {
        Event::Incoming(Incoming::Publish(publish)) => Some(publish.payload.to_vec()),
        _ => None,
    }
}

/// Polls until a message arrives and returns its payload.
async fn await_payload(eventloop: &mut EventLoop) -> Result<Vec<u8>, Failure> {
    let mut payload = None;
    while payload.is_none() {
        payload = payload_of(timeout(STEP, eventloop.poll()).await??);
    }
    Ok(payload.unwrap_or_default())
}

async fn round_trip(broker: &MqttBroker, transport: Transport) -> Result<Vec<u8>, Failure> {
    let (client, mut eventloop) = AsyncClient::new(options(broker, transport), 10);
    client.subscribe(TOPIC, QoS::AtLeastOnce).await?;
    await_suback(&mut eventloop).await?;
    client
        .publish(TOPIC, QoS::AtLeastOnce, false, "hello")
        .await?;
    await_payload(&mut eventloop).await
}

async fn handshake_with_untrusted_ca(broker: &MqttBroker) -> Result<bool, Failure> {
    let other_ca = TestCa::generate()?;
    let transport = trusting(other_ca.ca_pem());
    let (_client, mut eventloop) = AsyncClient::new(options(broker, transport), 10);
    Ok(timeout(STEP, eventloop.poll()).await?.is_err())
}

#[test]
fn plain_broker_round_trips_a_message() {
    let broker = MqttBroker::start_plain().expect("broker");
    assert!(broker.ca_pem().is_none());

    let payload = block_on(round_trip(&broker, Transport::Tcp))
        .expect("runtime")
        .expect("round trip");

    assert_eq!(payload, b"hello");
}

#[test]
fn tls_broker_round_trips_a_message_when_its_ca_is_trusted() {
    let broker = MqttBroker::start_tls().expect("broker");
    let transport = trusting(broker.ca_pem().expect("tls broker exposes its ca"));

    let payload = block_on(round_trip(&broker, transport))
        .expect("runtime")
        .expect("round trip");

    assert_eq!(payload, b"hello");
}

#[test]
fn tls_handshake_fails_when_the_ca_is_not_trusted() {
    let broker = MqttBroker::start_tls().expect("broker");

    let failed = block_on(handshake_with_untrusted_ca(&broker))
        .expect("runtime")
        .expect("poll finished in time");

    assert!(failed);
}
