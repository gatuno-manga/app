//! The connect over the network: rumqttc, MQTT 3.1.1, over plain TCP or TLS. It opens the
//! connection the request names and nothing else; two tasks then drive it until the client
//! hangs up or the connection is lost.
//!
//! rumqttc ends a connect that has no answer after its own default of 5 s, as a network error.
//! The connect timeout of the design, its count and the retries are #597.
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

use std::collections::{HashMap, VecDeque};
use std::io::{Error as IoError, ErrorKind};
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rumqttc::tokio_rustls::rustls;
use rumqttc::{
    AsyncClient, ConnectReturnCode, ConnectionError, Event as Polled, EventLoop, MqttOptions,
    Outgoing, Packet, QoS, SubAck, SubscribeReasonCode, TlsError, Transport,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::sync::oneshot;

use crate::link::{Command, ConnectFailure, ConnectReply, ConnectRequest, Event, Grant, Link};
use crate::outcome::Security;
use crate::tls::Trust;

/// The keep-alive of the connection, as v0.4.1 sets it.
pub const KEEP_ALIVE: Duration = Duration::from_secs(20);
/// How many requests may wait for the connection task.
const REQUEST_CAPACITY: usize = 16;

/// Opens the connection and waits for the broker's answer to the connect.
pub(super) async fn connect(trust: &Trust, request: ConnectRequest) -> ConnectReply {
    let (client, mut eventloop) = AsyncClient::new(options_of(trust, &request), REQUEST_CAPACITY);
    drop(request);
    match eventloop.poll().await {
        Ok(Polled::Incoming(Packet::ConnAck(_))) => Ok(start(client, eventloop)),
        Ok(_) => Err(ConnectFailure::Network),
        Err(error) => Err(failure_of(&error)),
    }
}

fn options_of(trust: &Trust, request: &ConnectRequest) -> MqttOptions {
    let mut options = MqttOptions::new(&request.client_id, bare_host(&request.host), request.port);
    options.set_keep_alive(KEEP_ALIVE);
    options.set_clean_session(true);
    options.set_credentials(&request.username, request.password.expose());
    options.set_transport(match request.security {
        Security::Plain => Transport::Tcp,
        Security::Tls => tls_transport(trust),
    });
    options
}

/// The host as rumqttc 0.25 needs it, without the brackets of an IPv6 literal (#682). rumqttc
/// uses the one string for the socket address, which it builds as `{host}:{port}`, and as the
/// TLS server name, which it parses with `ServerName::try_from`. The parse fails on
/// `[::1]` and accepts `::1`; the resolver splits `::1:8884` at the last colon, so the socket
/// address still resolves. A DNS name and an IPv4 literal pass through unchanged.
fn bare_host(host: &str) -> &str {
    host.strip_prefix('[')
        .and_then(|inner| inner.strip_suffix(']'))
        .unwrap_or(host)
}

/// The one place a TLS configuration is handed to rumqttc.
#[expect(
    clippy::disallowed_methods,
    reason = "the configuration handed over is the platform verifier's, built by `Trust` alone"
)]
fn tls_transport(trust: &Trust) -> Transport {
    Transport::tls_with_config(rumqttc::TlsConfiguration::Rustls(trust.config()))
}

fn failure_of(error: &ConnectionError) -> ConnectFailure {
    match error {
        ConnectionError::ConnectionRefused(code) => refusal_of(*code),
        ConnectionError::Tls(TlsError::Io(error)) => handshake_failure_of(error),
        ConnectionError::Tls(_) => ConnectFailure::Tls,
        ConnectionError::Io(error) => socket_failure_of(error),
        _ => ConnectFailure::Network,
    }
}

/// Only the two return codes about the credentials are a rejection.
const fn refusal_of(code: ConnectReturnCode) -> ConnectFailure {
    match code {
        ConnectReturnCode::BadUserNamePassword | ConnectReturnCode::NotAuthorized => {
            ConnectFailure::Rejected
        }
        _ => ConnectFailure::Network,
    }
}

/// A failure while the TLS handshake ran. What rustls refused (the certificate, the host name,
/// an answer that is not TLS) is a TLS failure; a socket that broke meanwhile is not.
fn handshake_failure_of(error: &IoError) -> ConnectFailure {
    let refused = error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<rustls::Error>())
        .is_some();
    if refused {
        ConnectFailure::Tls
    } else {
        ConnectFailure::Network
    }
}

fn socket_failure_of(error: &IoError) -> ConnectFailure {
    match error.kind() {
        ErrorKind::ConnectionRefused => ConnectFailure::ConnectionRefused,
        _ => ConnectFailure::Network,
    }
}

/// Starts the two tasks of an accepted connection and gives the client its end.
fn start(client: AsyncClient, eventloop: EventLoop) -> Link {
    let (link, far) = Link::pair();
    let acks = Arc::new(Acks::over(client));
    tokio::spawn(serve(far.commands, Arc::clone(&acks)));
    tokio::spawn(receive(eventloop, far.events, acks));
    link
}

/// Passes the client's commands on. When the client hangs up it asks for the MQTT disconnect;
/// [`receive`] ends once that is sent.
async fn serve(mut commands: UnboundedReceiver<Command>, acks: Arc<Acks>) {
    while let Some(Command::Subscribe { topic, answer }) = commands.recv().await {
        ask(&acks, topic, answer).await;
    }
    // An error means the connection is already gone.
    acks.client.disconnect().await.ok();
}

/// Polls the connection until it is lost or the disconnect is sent. Dropping the event loop
/// closes the socket, and dropping `events` tells the client.
async fn receive(mut eventloop: EventLoop, events: UnboundedSender<Event>, acks: Arc<Acks>) {
    let mut flow = ControlFlow::Continue(());
    while flow.is_continue() {
        let polled = eventloop.poll().await;
        let next = |polled| handle(polled, &events, &acks);
        flow = polled.map_or(ControlFlow::Break(()), next);
    }
    acks.close();
}

fn handle(polled: Polled, events: &UnboundedSender<Event>, acks: &Acks) -> ControlFlow<()> {
    match polled {
        Polled::Incoming(Packet::Publish(publish)) => forward(publish, events),
        Polled::Incoming(Packet::SubAck(suback)) => acks.acked(&suback),
        Polled::Outgoing(Outgoing::Subscribe(packet_id)) => acks.sent(packet_id),
        Polled::Outgoing(Outgoing::Disconnect) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    }
}

/// Ends the connection when the client no longer listens.
fn forward(publish: rumqttc::Publish, events: &UnboundedSender<Event>) -> ControlFlow<()> {
    let message = Event::Message {
        topic: publish.topic,
        payload: publish.payload.to_vec(),
    };
    match events.send(message) {
        Ok(()) => ControlFlow::Continue(()),
        Err(_) => ControlFlow::Break(()),
    }
}

/// Hands one subscription to the connection. The request waits for room in the queue of
/// rumqttc, so a burst of subscriptions is slowed down and none is refused. It fails only when
/// the connection is gone (the caller then reads a lost connection, which it is) or for a topic
/// filter rumqttc finds invalid, which the client has already refused as `InvalidTopic`.
async fn ask(acks: &Acks, topic: String, answer: oneshot::Sender<Grant>) {
    if !acks.queue(answer) {
        return;
    }
    let sent = acks.client.subscribe(topic, QoS::AtLeastOnce).await;
    if sent.is_err() {
        acks.unqueue();
    }
}

/// The subscriptions the broker has not answered yet. rumqttc numbers a request only when it
/// sends it, so an answer is matched in two steps: requests are sent in the order they were
/// asked, and the broker's answer names the number of the one it is for.
#[derive(Debug)]
struct Acks {
    client: AsyncClient,
    waiting: Mutex<Waiting>,
}

#[derive(Debug, Default)]
struct Waiting {
    asked: VecDeque<oneshot::Sender<Grant>>,
    sent: HashMap<u16, oneshot::Sender<Grant>>,
    closed: Option<Closed>,
}

/// The connection is gone: a later request is answered at once, by dropping its sender.
#[derive(Debug)]
struct Closed;

impl Acks {
    fn over(client: AsyncClient) -> Self {
        Self {
            client,
            waiting: Mutex::new(Waiting::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts the answer in line before the request goes out, so it is there when rumqttc says it
    /// sent the request. `false` once the connection is gone: the answer is dropped.
    fn queue(&self, answer: oneshot::Sender<Grant>) -> bool {
        let mut waiting = self.lock();
        let open = waiting.closed.is_none();
        open.then(|| waiting.asked.push_back(answer));
        drop(waiting);
        open
    }

    /// Takes the last answer out of line again: its request never went out.
    fn unqueue(&self) {
        self.lock().asked.pop_back();
    }

    fn sent(&self, packet_id: u16) -> ControlFlow<()> {
        let mut waiting = self.lock();
        let answer = waiting.asked.pop_front();
        answer.and_then(|answer| waiting.sent.insert(packet_id, answer));
        drop(waiting);
        ControlFlow::Continue(())
    }

    fn acked(&self, suback: &SubAck) -> ControlFlow<()> {
        let answer = self.lock().sent.remove(&suback.pkid);
        // The caller may have stopped waiting; that is not an error.
        answer.and_then(|answer| answer.send(grant_of(suback)).ok());
        ControlFlow::Continue(())
    }

    /// Drops every waiting answer, and every later one.
    fn close(&self) {
        let mut waiting = self.lock();
        waiting.closed = Some(Closed);
        waiting.asked.clear();
        waiting.sent.clear();
        drop(waiting);
    }
}

/// Granted only when the broker granted every topic of the request, and there was one.
fn grant_of(suback: &SubAck) -> Grant {
    let refused = suback
        .return_codes
        .iter()
        .any(|code| matches!(code, SubscribeReasonCode::Failure));
    if refused || suback.return_codes.is_empty() {
        Grant::Refused
    } else {
        Grant::Granted
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Error as IoError, ErrorKind};
    use std::net::ToSocketAddrs;

    use rumqttc::tokio_rustls::rustls;
    use rumqttc::tokio_rustls::rustls::pki_types::ServerName;
    use rumqttc::{ConnectReturnCode, ConnectionError, TlsError};

    use super::{bare_host, failure_of};
    use crate::link::ConnectFailure;

    #[test]
    fn an_ipv6_literal_loses_its_brackets_and_other_hosts_keep_their_name() {
        assert_eq!(bare_host("[::1]"), "::1");
        assert_eq!(bare_host("[2001:db8::1]"), "2001:db8::1");
        assert_eq!(bare_host("gatuno.example"), "gatuno.example");
        assert_eq!(bare_host("10.0.2.2"), "10.0.2.2");
    }

    /// The TLS server name rumqttc parses from the host: the brackets made it fail.
    #[test]
    fn the_bare_ipv6_host_is_a_server_name() {
        assert!(ServerName::try_from("[::1]").is_err(), "the bug of #682");
        let name = ServerName::try_from(bare_host("[2001:db8::1]"));
        assert!(matches!(name, Ok(ServerName::IpAddress(_))));
    }

    /// The socket address rumqttc builds, `{host}:{port}`, still resolves without brackets.
    #[test]
    fn the_bare_ipv6_host_still_makes_a_socket_address() {
        let address = format!("{}:8884", bare_host("[::1]"));
        let found: Vec<_> = address.to_socket_addrs().expect("an address").collect();
        assert_eq!(found.len(), 1);
        assert!(
            found
                .iter()
                .all(|found| found.is_ipv6() && found.port() == 8884)
        );
    }

    fn refused_by_broker(code: ConnectReturnCode) -> ConnectFailure {
        failure_of(&ConnectionError::ConnectionRefused(code))
    }

    fn during_handshake(error: IoError) -> ConnectFailure {
        failure_of(&ConnectionError::Tls(TlsError::Io(error)))
    }

    #[test]
    fn only_the_credential_return_codes_are_a_rejection() {
        let rejected = [
            ConnectReturnCode::BadUserNamePassword,
            ConnectReturnCode::NotAuthorized,
        ];
        let other = [
            ConnectReturnCode::RefusedProtocolVersion,
            ConnectReturnCode::BadClientId,
            ConnectReturnCode::ServiceUnavailable,
        ];
        assert_eq!(
            rejected.map(refused_by_broker),
            [ConnectFailure::Rejected; 2]
        );
        assert_eq!(other.map(refused_by_broker), [ConnectFailure::Network; 3]);
    }

    #[test]
    fn what_rustls_refuses_is_a_tls_failure() {
        let alert = rustls::Error::AlertReceived(rustls::AlertDescription::UnknownCA);
        let refused = IoError::new(ErrorKind::InvalidData, alert);
        assert_eq!(during_handshake(refused), ConnectFailure::Tls);
        let no_usable_root = failure_of(&ConnectionError::Tls(TlsError::NoValidCertInChain));
        assert_eq!(no_usable_root, ConnectFailure::Tls);
    }

    #[test]
    fn a_socket_that_breaks_during_the_handshake_is_a_network_error() {
        let reset = IoError::from(ErrorKind::ConnectionReset);
        assert_eq!(during_handshake(reset), ConnectFailure::Network);
        let ended = IoError::new(ErrorKind::UnexpectedEof, "tls handshake eof");
        assert_eq!(during_handshake(ended), ConnectFailure::Network);
    }

    #[test]
    fn a_refused_socket_is_not_a_network_error() {
        let refused = IoError::from(ErrorKind::ConnectionRefused);
        let unreachable = IoError::from(ErrorKind::TimedOut);
        assert_eq!(
            failure_of(&ConnectionError::Io(refused)),
            ConnectFailure::ConnectionRefused
        );
        assert_eq!(
            failure_of(&ConnectionError::Io(unreachable)),
            ConnectFailure::Network
        );
        assert_eq!(
            failure_of(&ConnectionError::NetworkTimeout),
            ConnectFailure::Network
        );
    }
}
