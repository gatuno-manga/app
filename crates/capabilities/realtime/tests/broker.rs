//! The client over real sockets (#378): the plain `MqttBroker` of the testkit, and listeners of
//! this file for what that broker cannot do (it closes a connection it does not accept, where
//! a real broker answers with a return code).

use std::error::Error;
use std::future::Future;
use std::io::ErrorKind;
use std::net::{Ipv4Addr, TcpListener as StdListener};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_realtime::{
    Broker, Config, ConnectOutcome, Realtime, Security, Status, SubscribeError, Subscription,
};
use gatuno_session::Session;
use gatuno_testkit::{MqttBroker, block_on, signed_in_session};
use rumqttc::{AsyncClient, Event, EventLoop, MqttOptions, Packet, QoS};
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio::time::timeout;

type Failure = Box<dyn Error + Send + Sync>;

/// The user of `signed_in_session`.
const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const TOPIC: &str = "users/123e4567-e89b-12d3-a456-426614174000/reading-progress";
/// The api of the test server; nothing listens there and nothing may connect to it.
const SERVER: &str = "http://127.0.0.1:3000";
const DEVICE: &str = "device-1";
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

const fn plain(port: u16) -> Broker {
    Broker::Advertised {
        port,
        security: Security::Plain,
    }
}

/// A client of `server` over the network, with a session signed in on `issuer`.
fn try_client(server: &str, issuer: &str) -> Result<(Realtime, Arc<Session>), Failure> {
    let session = signed_in_session(&ServerOrigin::new(issuer)?)?;
    let address = ServerAddress::new(server)?;
    let config = Config::new(Arc::clone(&session), Some(address), DEVICE);
    Ok((Realtime::build(config)?, session))
}

fn text(payload: &[u8]) -> Option<String> {
    String::from_utf8(payload.to_vec()).ok()
}

async fn subscribed(realtime: &Realtime) -> Result<Subscription<String>, Failure> {
    Ok(soon(realtime.subscribe(TOPIC, text)).await??)
}

/// Publishes one message as another client of the broker and waits for the broker's
/// acknowledgement.
async fn publish(port: u16, name: &str, payload: &str) -> Result<(), Failure> {
    let mut options = MqttOptions::new(name, "127.0.0.1", port);
    options.set_keep_alive(Duration::from_secs(5));
    let (client, mut eventloop) = AsyncClient::new(options, 10);
    publish_from(&client, &mut eventloop, payload).await
}

/// [`publish`] from a client the caller has.
async fn publish_from(
    client: &AsyncClient,
    eventloop: &mut EventLoop,
    payload: &str,
) -> Result<(), Failure> {
    client
        .publish(TOPIC, QoS::AtLeastOnce, false, payload)
        .await?;
    while !matches!(
        soon(eventloop.poll()).await??,
        Event::Incoming(Packet::PubAck(_))
    ) {}
    Ok(())
}

/// What a client put in its MQTT connect.
#[derive(Debug, Default, PartialEq, Eq)]
struct SeenConnect {
    client_id: String,
    username: Option<String>,
    password: Option<String>,
}

async fn read_text(stream: &mut TcpStream) -> Result<String, Failure> {
    let length = stream.read_u16().await?;
    let mut bytes = vec![0; usize::from(length)];
    stream.read_exact(&mut bytes).await?;
    Ok(String::from_utf8(bytes)?)
}

/// A field that is there only when its flag is set.
async fn read_flagged(stream: &mut TcpStream, flag: u8) -> Result<Option<String>, Failure> {
    if flag == 0 {
        return Ok(None);
    }
    Ok(Some(read_text(stream).await?))
}

/// Reads an MQTT 3.1.1 connect up to its payload and returns the connect flags: the fixed
/// header, the protocol name and level, the flags and the keep-alive.
async fn read_connect_head(stream: &mut TcpStream) -> Result<u8, Failure> {
    let kind = stream.read_u8().await?;
    while stream.read_u8().await? >= 0x80 {}
    let protocol = read_text(stream).await?;
    let (_level, flags) = (stream.read_u8().await?, stream.read_u8().await?);
    let _keep_alive = stream.read_u16().await?;
    let known = kind == 0x10 && protocol == "MQTT" && flags & 0x04 == 0;
    known
        .then_some(flags)
        .ok_or_else(|| "not a connect without a will".into())
}

/// Reads an MQTT 3.1.1 connect without a will: after the head come the client id, the username
/// and the password.
async fn read_connect(stream: &mut TcpStream) -> Result<SeenConnect, Failure> {
    let flags = read_connect_head(stream).await?;
    Ok(SeenConnect {
        client_id: read_text(stream).await?,
        username: read_flagged(stream, flags & 0x80).await?,
        password: read_flagged(stream, flags & 0x40).await?,
    })
}

/// Accepts one client, reads its connect and answers with `return_code`, as a broker does. The
/// socket stays open until the client closes it.
async fn answer_one(listener: TcpListener, return_code: u8) -> Result<SeenConnect, Failure> {
    let (mut stream, _peer) = listener.accept().await?;
    let seen = read_connect(&mut stream).await?;
    stream.write_all(&[0x20, 0x02, 0x00, return_code]).await?;
    tokio::spawn(async move {
        let mut rest = Vec::new();
        // Whatever the client sends until it leaves is not looked at.
        stream.read_to_end(&mut rest).await.ok();
    });
    Ok(seen)
}

/// A listener that answers the first connect with `return_code`, and its port.
async fn answering(
    return_code: u8,
) -> Result<(u16, JoinHandle<Result<SeenConnect, Failure>>), Failure> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
    let port = listener.local_addr()?.port();
    Ok((port, tokio::spawn(answer_one(listener, return_code))))
}

/// The outcome of a connect to a listener that answers with `return_code`, and what it saw.
async fn outcome_of_code(return_code: u8) -> Result<(ConnectOutcome, SeenConnect), Failure> {
    let (port, listener) = answering(return_code).await?;
    let (realtime, _session) = try_client(SERVER, SERVER)?;
    let outcome = soon(realtime.connect_once(plain(port))).await?;
    Ok((outcome, soon(listener).await???))
}

/// Takes one connection and closes it without a word.
async fn accept_and_close(listener: TcpListener) -> std::io::Result<()> {
    listener.accept().await.map(drop)
}

/// A listening socket nobody accepts on: a connection to it waits in its queue.
fn idle_listener() -> Result<(StdListener, u16), Failure> {
    let listener = StdListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    listener.set_nonblocking(true)?;
    let port = listener.local_addr()?.port();
    Ok((listener, port))
}

/// Whether nothing connected to the listener.
fn untouched(listener: &StdListener) -> bool {
    matches!(listener.accept(), Err(error) if error.kind() == ErrorKind::WouldBlock)
}

#[test]
fn it_connects_to_the_plain_broker_and_receives_the_reading_progress() {
    let broker = MqttBroker::start_plain().expect("broker");
    let port = broker.addr().port();
    run!(async {
        let (realtime, _session) = try_client(SERVER, SERVER).expect("client");
        let outcome = soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::Connected);
        let mut stream = subscribed(&realtime).await.expect("subscription");
        // One publisher for both: the router of the broker reuses the number of a connection it
        // has just removed, and the late close of a first publisher could end the second.
        let payloads = [(TOPIC, b"page 12".to_vec()), (TOPIC, b"page 13".to_vec())];
        publish_all(port, &payloads).await.expect("published");
        let first = soon(stream.next()).await.expect("in time");
        let second = soon(stream.next()).await.expect("in time");
        assert_eq!(first.as_deref(), Some("page 12"));
        assert_eq!(second.as_deref(), Some("page 13"));
    });
}

/// What goes on the wire: the user id as the username, the session's access token as the
/// password, and a client id of this user and device.
#[test]
fn the_broker_gets_the_user_id_and_the_access_token() {
    run!(async {
        let (port, listener) = answering(0).await.expect("listener");
        let (realtime, session) = try_client(SERVER, SERVER).expect("client");
        let outcome = soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        let seen = soon(listener)
            .await
            .expect("in time")
            .expect("task")
            .expect("connect");
        let origin = ServerOrigin::new(SERVER).expect("origin");
        let token = session.access_token_for(&origin).expect("token");
        assert_eq!(outcome, ConnectOutcome::Connected);
        assert_eq!(seen.client_id, format!("gatuno_app_{USER}_{DEVICE}"));
        assert_eq!(seen.username.as_deref(), Some(USER));
        assert_eq!(seen.password.as_deref(), Some(token.expose()));
    });
}

#[test]
fn a_broker_that_refuses_the_credentials_is_a_rejection() {
    run!(async {
        let (bad_credentials, _seen) = outcome_of_code(4).await.expect("answered");
        let (not_authorised, _seen) = outcome_of_code(5).await.expect("answered");
        assert_eq!(bad_credentials, ConnectOutcome::Rejected);
        assert_eq!(not_authorised, ConnectOutcome::Rejected);
    });
}

/// "Server unavailable" says nothing about the credentials.
#[test]
fn another_return_code_is_a_network_error() {
    run!(async {
        let (unavailable, _seen) = outcome_of_code(3).await.expect("answered");
        assert_eq!(unavailable, ConnectOutcome::NetworkError);
    });
}

#[test]
fn a_port_nobody_listens_on_is_connection_refused() {
    run!(async {
        let (listener, port) = idle_listener().expect("listener");
        drop(listener);
        let (realtime, _session) = try_client(SERVER, SERVER).expect("client");
        let outcome = soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::ConnectionRefused);
    });
}

/// The port answers, and the connection ends before the broker says anything.
#[test]
fn a_connection_that_breaks_is_a_network_error() {
    run!(async {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .expect("listener");
        let port = listener.local_addr().expect("address").port();
        let closing = tokio::spawn(accept_and_close(listener));
        let (realtime, _session) = try_client(SERVER, SERVER).expect("client");
        let outcome = soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        closing.await.expect("task").expect("accepted");
        assert_eq!(outcome, ConnectOutcome::NetworkError);
    });
}

#[test]
fn an_https_server_with_the_tls_flag_off_opens_no_connection() {
    run!(async {
        let (listener, port) = idle_listener().expect("listener");
        let server = "https://127.0.0.1";
        let (realtime, _session) = try_client(server, server).expect("client");
        let outcome = soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::InsecureBrokerRefused);
        assert!(untouched(&listener));
    });
}

#[test]
fn no_broker_is_an_outcome() {
    run!(async {
        let (realtime, _session) = try_client(SERVER, SERVER).expect("client");
        let outcome = soon(realtime.connect_once(Broker::None))
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::NoBroker);
    });
}

/// The negative test of the origin rule on a real socket: the tokens were issued by
/// `localhost`, the server of this client is `127.0.0.1`, and its broker port is open.
#[test]
fn the_credentials_of_another_host_open_no_connection() {
    run!(async {
        let (listener, port) = idle_listener().expect("listener");
        let (realtime, _session) = try_client(SERVER, "http://localhost:3000").expect("client");
        let outcome = soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        assert_eq!(outcome, ConnectOutcome::NoSession);
        assert!(untouched(&listener));
    });
}

#[test]
fn a_message_after_the_sign_out_is_dropped_and_the_stream_ends() {
    let broker = MqttBroker::start_plain().expect("broker");
    let port = broker.addr().port();
    run!(async {
        let (realtime, session) = try_client(SERVER, SERVER).expect("client");
        soon(realtime.connect_once(plain(port)))
            .await
            .expect("in time");
        let mut stream = subscribed(&realtime).await.expect("subscription");
        // Connected before the sign-out. The router of the broker ends a client that says goodbye
        // twice, at its disconnect and at the close of its socket, and gives the number of that
        // connection to the next client in between: the second end would reset a publisher that
        // connects after the sign-out.
        let (publisher, mut eventloop) = settled(port).await.expect("publisher");
        session.detach();
        publish_from(&publisher, &mut eventloop, "for the previous user")
            .await
            .expect("published");
        assert_eq!(soon(stream.next()).await.expect("in time"), None);
        let after = realtime.subscribe(TOPIC, text).await;
        assert_eq!(after.err(), Some(SubscribeError::NotConnected));
    });
}

#[test]
fn disconnect_ends_the_stream_and_a_new_connect_starts_afresh() {
    let broker = MqttBroker::start_plain().expect("broker");
    let port = broker.addr().port();
    run!(async {
        // The relay tells when the broker is done with the first connection: both connect with
        // the same client id, and a broker that gets the second before it has handled the end of
        // the first may end the new one.
        let relay = Relay::start(port).await.expect("relay");
        let (realtime, _session) = try_client(SERVER, SERVER).expect("client");
        soon(realtime.connect_once(plain(relay.port)))
            .await
            .expect("in time");
        let mut first = subscribed(&realtime).await.expect("subscription");
        realtime.disconnect();
        assert_eq!(soon(first.next()).await.expect("in time"), None);
        let between = realtime.subscribe(TOPIC, text).await;
        assert_eq!(between.err(), Some(SubscribeError::NotConnected));
        let _probe = broker_is_done_with(&relay, port).await.expect("settled");

        let again = soon(realtime.connect_once(plain(relay.port)))
            .await
            .expect("in time");
        let mut second = subscribed(&realtime).await.expect("subscription");
        publish(port, "publisher", "after")
            .await
            .expect("published");
        let next = soon(second.next()).await.expect("in time");
        assert_eq!(again, ConnectOutcome::Connected);
        assert_eq!(next.as_deref(), Some("after"));
    });
}

/// Connects a client of the broker and waits for its acknowledgement. The caller keeps the
/// returned client open, so that its close cannot reach the broker later.
async fn settled(port: u16) -> Result<(AsyncClient, EventLoop), Failure> {
    let options = MqttOptions::new("probe", "127.0.0.1", port);
    let (client, mut eventloop) = AsyncClient::new(options, 10);
    while !matches!(
        soon(eventloop.poll()).await??,
        Event::Incoming(Packet::ConnAck(_))
    ) {}
    Ok((client, eventloop))
}

async fn finished(pipes: Vec<JoinHandle<()>>) -> Result<(), Failure> {
    for pipe in pipes {
        soon(pipe).await??;
    }
    Ok(())
}

/// Waits until the broker is done with the connections of `relay`, and gives the probe client
/// that proves it.
async fn broker_is_done_with(
    relay: &Relay,
    port: u16,
) -> Result<(AsyncClient, EventLoop), Failure> {
    relay.drained().await?;
    // The router handles the events of its connections in order: once it has accepted a
    // connection that began after the close, it has handled the end of the first.
    settled(port).await
}

/// A TCP relay in front of a broker whose connections a test can cut, which the broker of the
/// testkit cannot do to a client.
struct Relay {
    port: u16,
    upstream: u16,
    pipes: Arc<Mutex<Vec<JoinHandle<()>>>>,
    accepting: JoinHandle<()>,
}

/// Forwards one client to the broker until either side closes.
async fn pipe(mut client: TcpStream, upstream: u16) {
    if let Ok(mut broker) = TcpStream::connect((Ipv4Addr::LOCALHOST, upstream)).await {
        copy_bidirectional(&mut client, &mut broker).await.ok();
    }
}

async fn relay_all(listener: TcpListener, upstream: u16, pipes: Arc<Mutex<Vec<JoinHandle<()>>>>) {
    while let Ok((client, _address)) = listener.accept().await {
        let handle = tokio::spawn(pipe(client, upstream));
        pipes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(handle);
    }
}

impl Relay {
    async fn start(upstream: u16) -> Result<Self, Failure> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let port = listener.local_addr()?.port();
        let pipes = Arc::new(Mutex::new(Vec::new()));
        let accepting = tokio::spawn(relay_all(listener, upstream, Arc::clone(&pipes)));
        Ok(Self {
            port,
            upstream,
            pipes,
            accepting,
        })
    }

    /// Waits until the broker has closed every connection that went through the relay, which it
    /// does after it has handled the client's disconnect.
    async fn drained(&self) -> Result<(), Failure> {
        let pipes: Vec<_> = self
            .pipes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .drain(..)
            .collect();
        finished(pipes).await
    }

    /// Closes every connection through the relay, as a broker that drops its clients.
    fn cut(&self) {
        let mut pipes = self.pipes.lock().unwrap_or_else(PoisonError::into_inner);
        pipes.drain(..).for_each(|handle| handle.abort());
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.cut();
        self.accepting.abort();
    }
}

async fn becomes(realtime: &Realtime, status: Status) -> Result<(), Failure> {
    let mut watched = realtime.status();
    soon(watched.wait_for(|now| *now == status)).await??;
    Ok(())
}

/// Publishes `payloads`, each as `(topic, bytes)`, from one client and waits for the broker to
/// acknowledge every one.
async fn publish_all(port: u16, payloads: &[(&str, Vec<u8>)]) -> Result<(), Failure> {
    let mut options = MqttOptions::new("publisher-many", "127.0.0.1", port);
    options.set_keep_alive(Duration::from_secs(5));
    let (client, mut eventloop) = AsyncClient::new(options, 10);
    for (topic, payload) in payloads {
        client
            .publish(*topic, QoS::AtLeastOnce, false, payload.clone())
            .await?;
    }
    let mut pending = payloads.len();
    while pending > 0 {
        let event = soon(eventloop.poll()).await??;
        pending = pending.saturating_sub(usize::from(matches!(
            event,
            Event::Incoming(Packet::PubAck(_))
        )));
    }
    Ok(())
}

/// Reads the next message of the stream and compares it with `expected`.
async fn expect_next(stream: &mut Subscription<String>, expected: &str) -> Result<(), Failure> {
    assert_eq!(soon(stream.next()).await?.as_deref(), Some(expected));
    Ok(())
}

/// The broker drops the client; it connects again, and the stream gets the next message.
async fn recover(
    relay: &Relay,
    realtime: &Realtime,
    stream: &mut Subscription<String>,
) -> Result<(), Failure> {
    relay.cut();
    becomes(realtime, Status::Connecting).await?;
    becomes(realtime, Status::Live).await?;
    publish(relay.upstream, "publisher-2", "after").await?;
    expect_next(stream, "after").await
}

async fn dropped_then_reconnected(port: u16) -> Result<(), Failure> {
    let relay = Relay::start(port).await?;
    let (realtime, _session) = try_client(SERVER, SERVER)?;
    realtime.connect(plain(relay.port));
    becomes(&realtime, Status::Live).await?;
    let mut stream = subscribed(&realtime).await?;
    publish(port, "publisher-1", "before").await?;
    expect_next(&mut stream, "before").await?;
    recover(&relay, &realtime, &mut stream).await
}

#[test]
fn a_client_the_broker_drops_reconnects_and_subscribes_again() {
    let broker = MqttBroker::start_plain().expect("broker");
    run!(dropped_then_reconnected(broker.addr().port())).expect("reconnected");
}

async fn foreign_and_rejected(port: u16) -> Result<(), Failure> {
    let (realtime, _session) = try_client(SERVER, SERVER)?;
    realtime.connect(plain(port));
    becomes(&realtime, Status::Live).await?;
    let mut stream = subscribed(&realtime).await?;

    let foreign = "users/00000000-0000-0000-0000-000000000000/reading-progress";
    let payloads = [
        (foreign, b"not yours".to_vec()),
        (TOPIC, vec![0xff, 0xfe]),
        (TOPIC, b"fine".to_vec()),
    ];
    publish_all(port, &payloads).await?;
    expect_next(&mut stream, "fine").await?;
    assert_eq!(*realtime.status().borrow(), Status::Live);
    Ok(())
}

/// The broker has no access rules, so a foreign topic reaches the client only if the client
/// asked for it: this checks that nothing but the topic of the caller reaches the stream.
#[test]
fn a_foreign_topic_and_a_rejected_payload_leave_the_stream_and_the_connection_up() {
    let broker = MqttBroker::start_plain().expect("broker");
    run!(foreign_and_rejected(broker.addr().port())).expect("delivered");
}
