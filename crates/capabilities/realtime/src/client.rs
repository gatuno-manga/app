//! The client: which broker a connect goes to and with which credentials, the generation rule,
//! and the subscriptions of the connection.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::task::Poll;

use gatuno_core::{RequestScope, ServerAddress, ServerOrigin};
use gatuno_session::{RefreshError, Session, Token};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::{oneshot, watch};
use tokio::task::AbortHandle;

use crate::connector::Connector;
use crate::endpoint::{Endpoint, Scheme};
use crate::link::{Command, ConnectFailure, ConnectRequest, Event, Grant, Link};
use crate::outcome::{
    Broker, BuildError, ConnectOutcome, Security, ServerAlreadySet, SubscribeError,
};
use crate::subscription::{Routes, Sink, Subscription, sink_of};
use crate::tls::Trust;

/// What starts every client id; the user id and the device id follow.
const CLIENT_ID_PREFIX: &str = "gatuno_app";

/// What the client is built from, all values: `Core` reads the bootstrap file and the device
/// id and passes them in. This crate reads no file.
#[derive(Debug, Clone)]
pub struct Config {
    session: Arc<Session>,
    server: Option<ServerAddress>,
    device_id: String,
}

impl Config {
    /// The session, the server address (`None` before first set-up) and the device id, which
    /// makes the MQTT client id of this device.
    #[must_use]
    pub fn new(
        session: Arc<Session>,
        server: Option<ServerAddress>,
        device_id: impl Into<String>,
    ) -> Self {
        Self {
            session,
            server,
            device_id: device_id.into(),
        }
    }
}

/// The realtime capability object, built once by `gatuno-ffi` in tier order.
///
/// It never connects on its own: [`Realtime::connect`] and [`Realtime::disconnect`] are the
/// only entries that open and close the connection. Dropping it closes the connection.
#[derive(Debug)]
pub struct Realtime {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    session: Arc<Session>,
    server: OnceLock<ServerAddress>,
    device_id: String,
    connector: Connector,
    /// One attempt at a time: a second connect call waits for the first.
    attempts: tokio::sync::Mutex<()>,
    /// Bumped by every disconnect, under the lock of `state`: an attempt that is running is
    /// dropped, and one that ends just then keeps no connection.
    epoch: watch::Sender<u64>,
    state: Mutex<State>,
}

#[derive(Debug, Default)]
struct State {
    /// The number of the last connection kept.
    serial: u64,
    live: Option<Live>,
}

/// The connection that is up. Dropping it hangs up and ends its streams.
#[derive(Debug)]
struct Live {
    serial: u64,
    /// The (generation, user id) the connection was started for.
    scope: RequestScope,
    commands: UnboundedSender<Command>,
    routes: Arc<Routes>,
    pump: AbortHandle,
}

impl Drop for Live {
    fn drop(&mut self) {
        self.pump.abort();
        self.routes.clear();
    }
}

/// One attempt, decided before anything is sent.
#[derive(Debug)]
struct Plan {
    request: ConnectRequest,
    scope: RequestScope,
    epoch: u64,
    origin: ServerOrigin,
}

/// Who the connect is made as.
#[derive(Debug)]
struct Login {
    client_id: String,
    username: String,
    password: Token,
}

/// What the task that reads a connection needs.
#[derive(Debug)]
struct Feed {
    shared: Weak<Shared>,
    session: Arc<Session>,
    scope: RequestScope,
    routes: Arc<Routes>,
    serial: u64,
}

impl Realtime {
    /// Builds the client. It opens no connection.
    ///
    /// # Errors
    /// [`BuildError`] when the TLS client cannot be set up.
    pub fn build(config: Config) -> Result<Self, BuildError> {
        Ok(Self::over(config, Connector::Network(Trust::platform()?)))
    }

    pub(super) fn over(config: Config, connector: Connector) -> Self {
        let shared = Shared {
            session: config.session,
            server: config.server.map_or_else(OnceLock::new, OnceLock::from),
            device_id: config.device_id,
            connector,
            attempts: tokio::sync::Mutex::new(()),
            epoch: watch::Sender::new(0),
            state: Mutex::new(State::default()),
        };
        Self {
            shared: Arc::new(shared),
        }
    }

    #[cfg(feature = "test-support")]
    pub(super) fn connector(&self) -> &Connector {
        &self.shared.connector
    }

    /// The server address, `None` before first set-up.
    #[must_use]
    pub fn server(&self) -> Option<&ServerAddress> {
        self.shared.server.get()
    }

    /// Sets the server for first set-up. It is not for a server change, which restarts the
    /// process.
    ///
    /// # Errors
    /// [`ServerAlreadySet`] when a server is set; nothing changes.
    pub fn set_server(&self, address: ServerAddress) -> Result<(), ServerAlreadySet> {
        self.shared
            .server
            .set(address)
            .map_err(|_| ServerAlreadySet)
    }

    /// Makes one connect attempt to the broker the api advertises, on the host of the server
    /// address, and answers with how it ended. It never retries.
    ///
    /// The access token is read from the session for this attempt and goes only to that host.
    /// A broker that rejects it makes the session refresh it through its single-flight entry
    /// before this call returns, so the next attempt does not send the rejected token again.
    ///
    /// While a connection of the current session is up the call does nothing and answers
    /// [`ConnectOutcome::Connected`]. Two calls at once run one after the other. Dropping the
    /// future ends the attempt, and so do [`Realtime::disconnect`] and the end of the session:
    /// the attempt is dropped at once, and no refresh follows.
    ///
    /// It needs a tokio runtime.
    pub async fn connect(&self, broker: Broker) -> ConnectOutcome {
        let _turn = self.shared.attempts.lock().await;
        match self.shared.plan(broker) {
            Ok(plan) => attempt(&self.shared, plan).await,
            Err(settled) => settled,
        }
    }

    /// Closes the connection and ends its streams. An attempt that is running is dropped where
    /// it stands, so nothing more of it is sent, and its call answers
    /// [`ConnectOutcome::Disconnected`] whatever it had come to. It returns at once and waits on
    /// no network.
    pub fn disconnect(&self) {
        let ended = self.shared.hang_up();
        log_hang_up(ended.as_ref());
    }

    /// Subscribes to `topic` on the connection that is up and gives the messages `decode`
    /// accepts, as a stream. It returns once the broker has granted the subscription.
    ///
    /// `topic` is a topic name, matched exactly. A payload `decode` answers `None` for is
    /// dropped and the stream stays open. A second subscription to the same topic ends the
    /// stream of the first.
    ///
    /// # Errors
    /// [`SubscribeError`]: no connection of the current session is up, the topic is not a
    /// topic name, the broker refused, or the connection ended first.
    pub async fn subscribe<T, F>(
        &self,
        topic: &str,
        decode: F,
    ) -> Result<Subscription<T>, SubscribeError>
    where
        T: Send + 'static,
        F: Fn(&[u8]) -> Option<T> + Send + Sync + 'static,
    {
        ensure_topic_name(topic)?;
        let (sender, receiver) = unbounded_channel();
        let sink = sink_of(decode, sender);
        self.shared.subscribe(topic, &sink).await?;
        Ok(Subscription::new(receiver))
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Decides an attempt, or the outcome when none is made.
    fn plan(&self, broker: Broker) -> Result<Plan, ConnectOutcome> {
        let scope = self.session.scope();
        let epoch = epoch_without(self, &scope)?;
        let (port, security) = advertised(broker)?;
        let server = self.server.get().ok_or(ConnectOutcome::NoSession)?;
        let endpoint = Endpoint::of(server.origin()).ok_or(ConnectOutcome::NoSession)?;
        ensure_secure(endpoint.scheme, security)?;
        let origin = server.origin().clone();
        let login = self.login(&scope, &origin)?;
        let request = ConnectRequest {
            host: endpoint.host,
            port,
            security,
            client_id: login.client_id,
            username: login.username,
            password: login.password,
        };
        let plan = Plan {
            request,
            scope,
            epoch,
            origin,
        };
        Ok(plan)
    }

    /// The credentials of the attempt: the user of `scope` and the access token `origin`
    /// issued. The session hands the token out for no other origin, so a token never goes to
    /// the broker of another server.
    fn login(&self, scope: &RequestScope, origin: &ServerOrigin) -> Result<Login, ConnectOutcome> {
        let user = scope.user_id().ok_or(ConnectOutcome::NoSession)?;
        let password = self
            .session
            .access_token_for(origin)
            .ok_or(ConnectOutcome::NoSession)?;
        // The scope and the token are two reads: a token read after the session changed is
        // not the token of `scope`.
        self.ensure_current(scope)?;
        Ok(Login {
            client_id: format!("{CLIENT_ID_PREFIX}_{}_{}", user.as_str(), self.device_id),
            username: username_of(user.as_str()),
            password,
        })
    }

    fn ensure_current(&self, scope: &RequestScope) -> Result<(), ConnectOutcome> {
        scope
            .is_current(&self.session.scope())
            .then_some(())
            .ok_or(ConnectOutcome::NoSession)
    }

    /// The outcome of an attempt nobody wants any more: a disconnect came, or the session is
    /// no longer the one the attempt was made for. `None` while it is still wanted.
    fn abandoned(&self, plan: &Plan) -> Option<ConnectOutcome> {
        let disconnected = *self.epoch.borrow() != plan.epoch;
        match (disconnected, self.ensure_current(&plan.scope)) {
            (true, _) => Some(ConnectOutcome::Disconnected),
            (false, Err(outcome)) => Some(outcome),
            (false, Ok(())) => None,
        }
    }

    /// Ends when the attempt of `plan` is no longer wanted. It borrows nothing.
    fn unwanted(&self, plan: &Plan) -> impl Future<Output = ()> + Send + use<> {
        let disconnected = epoch_moved(self.epoch.subscribe(), plan.epoch);
        let moved = session_moved(Arc::clone(&self.session), plan.scope.clone());
        either(disconnected, moved)
    }

    /// After a rejection: makes the session refresh the token, unless it has already replaced
    /// it. The refresh runs on its own task, so a caller that is cancelled does not cancel it.
    async fn renew(&self, plan: &Plan) {
        let flight = tokio::spawn(refresh_unless_replaced(
            Arc::clone(&self.session),
            plan.origin.clone(),
            plan.request.password.clone(),
        ));
        // The attempt was rejected, whatever the refresh gives.
        flight.await.ok();
    }

    /// Closes the connection, if one is up, and bumps the epoch.
    fn hang_up(&self) -> Option<Live> {
        let mut state = self.lock();
        self.epoch
            .send_modify(|epoch| *epoch = epoch.wrapping_add(1));
        state.live.take()
    }

    /// Takes the connection out when it is still the one with this number.
    fn retire(&self, serial: u64) -> Option<Live> {
        self.lock().live.take_if(|live| live.serial == serial)
    }

    /// The command channel and the topics of the connection, when one of the current session
    /// is up.
    fn live_parts(&self) -> Option<(UnboundedSender<Command>, Arc<Routes>)> {
        let scope = self.session.scope();
        let state = self.lock();
        let parts = state
            .live
            .as_ref()
            .filter(|live| live.scope.is_current(&scope))
            .map(|live| (live.commands.clone(), Arc::clone(&live.routes)));
        drop(state);
        parts
    }

    /// Puts the sink in wait on the topic before the broker is asked, so a first subscription
    /// misses no message, and gives it the topic only once the broker granted: a subscription
    /// the broker refuses leaves the stream the topic had untouched.
    async fn subscribe(&self, topic: &str, sink: &Sink) -> Result<(), SubscribeError> {
        let (commands, routes) = self.live_parts().ok_or(SubscribeError::NotConnected)?;
        routes.stage(topic, Arc::clone(sink));
        let granted = ask(commands, topic).await;
        match granted {
            Ok(()) => routes.promote(topic, sink),
            Err(_) => routes.remove(topic, sink),
        }
        granted
    }
}

/// The epoch an attempt starts in. A connection of the current session settles the call; one
/// of an older session is dropped first.
fn epoch_without(shared: &Shared, scope: &RequestScope) -> Result<u64, ConnectOutcome> {
    let mut state = shared.lock();
    let current = state
        .live
        .as_ref()
        .is_some_and(|live| live.scope.is_current(scope));
    if current {
        return Err(ConnectOutcome::Connected);
    }
    let older = state.live.take();
    let epoch = *shared.epoch.borrow();
    drop(state);
    drop(older);
    Ok(epoch)
}

/// Runs `work` unless `stop` ends first, and then drops it where it stands. `stop` is asked
/// first, so it wins when both are ready.
async fn unless<T>(stop: impl Future<Output = ()>, work: impl Future<Output = T>) -> Option<T> {
    let (mut stop, mut work) = (pin!(stop), pin!(work));
    poll_fn(|context| match stop.as_mut().poll(context) {
        Poll::Ready(()) => Poll::Ready(None),
        Poll::Pending => work.as_mut().poll(context).map(Some),
    })
    .await
}

/// Ends when one of the two does.
async fn either(first: impl Future<Output = ()>, second: impl Future<Output = ()>) {
    unless(first, second).await;
}

/// Ends when a disconnect has moved the epoch on from `from`.
async fn epoch_moved(mut epoch: watch::Receiver<u64>, from: u64) {
    // An error means the client is gone, and the wait with it.
    epoch.wait_for(|now| *now != from).await.ok();
}

/// Ends when the session is no longer the one of `scope`: it ended or changed user. Every
/// such change sets the auth state, so the scope is read again after each.
async fn session_moved(session: Arc<Session>, scope: RequestScope) {
    let mut auth = session.auth_state();
    while scope.is_current(&session.scope()) && auth.changed().await.is_some() {}
}

/// The outcome of a failed attempt. One that is no longer wanted answers that and nothing
/// else; a rejection first makes the session refresh the token.
async fn failed(shared: &Shared, failure: ConnectFailure, plan: &Plan) -> ConnectOutcome {
    if let Some(outcome) = shared.abandoned(plan) {
        return outcome;
    }
    if failure == ConnectFailure::Rejected {
        shared.renew(plan).await;
    }
    match failure {
        ConnectFailure::ConnectionRefused => ConnectOutcome::ConnectionRefused,
        ConnectFailure::Tls => ConnectOutcome::TlsFailed,
        ConnectFailure::Rejected => ConnectOutcome::Rejected,
        ConnectFailure::Network => ConnectOutcome::NetworkError,
    }
}

fn log_hang_up(ended: Option<&Live>) {
    if ended.is_some() {
        log_disconnected();
    }
}

fn log_disconnected() {
    tracing::info!("disconnected from the broker");
}

/// The log line of a connect names the host and the port the client uses (`SYNC-G8`), and
/// never the token.
fn log_connecting(request: &ConnectRequest) {
    let (host, port, security) = (&request.host, request.port, request.security);
    tracing::info!(%host, port, ?security, "connecting to the broker");
}

fn log_ended(request: &ConnectRequest, outcome: ConnectOutcome) {
    let (host, port) = (&request.host, request.port);
    tracing::info!(%host, port, ?outcome, "the connect to the broker ended");
}

/// Asks the connection for the subscription and waits for the broker's answer. The command
/// channel is given up before the wait, so a connection that ends is not held open by it.
async fn ask(commands: UnboundedSender<Command>, topic: &str) -> Result<(), SubscribeError> {
    let (answer, answered) = oneshot::channel();
    let command = Command::Subscribe {
        topic: topic.to_owned(),
        answer,
    };
    commands
        .send(command)
        .map_err(|_| SubscribeError::ConnectionLost)?;
    drop(commands);
    match answered.await {
        Ok(Grant::Granted) => Ok(()),
        Ok(Grant::Refused) => Err(SubscribeError::Refused),
        Err(_) => Err(SubscribeError::ConnectionLost),
    }
}

/// The username of the connect: the user id, which is the `sub` of the access token. The
/// api's `mqtt-auth.controller.ts` denies any other, and reads it to authorise each topic.
fn username_of(user_id: &str) -> String {
    user_id.to_owned()
}

const fn advertised(broker: Broker) -> Result<(u16, Security), ConnectOutcome> {
    match broker {
        Broker::None => Err(ConnectOutcome::NoBroker),
        Broker::Advertised { port, security } => Ok((port, security)),
    }
}

/// An `https` server with a broker without TLS is refused: the token would cross in the clear.
const fn ensure_secure(scheme: Scheme, security: Security) -> Result<(), ConnectOutcome> {
    match (scheme, security) {
        (Scheme::Https, Security::Plain) => Err(ConnectOutcome::InsecureBrokerRefused),
        _ => Ok(()),
    }
}

fn ensure_topic_name(topic: &str) -> Result<(), SubscribeError> {
    let named = !topic.is_empty() && !topic.contains(['+', '#', '\0']);
    named.then_some(()).ok_or(SubscribeError::InvalidTopic)
}

/// Nothing to do when another refresh has already replaced the rejected token, or the session
/// is gone.
async fn refresh_unless_replaced(
    session: Arc<Session>,
    origin: ServerOrigin,
    rejected: Token,
) -> Result<(), RefreshError> {
    if session.access_token_for(&origin) != Some(rejected) {
        return Ok(());
    }
    session.refresh().await
}

/// One attempt, with its two log lines. A disconnect or the end of the session drops the
/// connect where it stands.
async fn attempt(shared: &Arc<Shared>, plan: Plan) -> ConnectOutcome {
    log_connecting(&plan.request);
    let connect = shared.connector.connect(plan.request.clone());
    let outcome = match unless(shared.unwanted(&plan), connect).await {
        Some(Ok(link)) => adopt(shared, link, &plan),
        Some(Err(failure)) => failed(shared, failure, &plan).await,
        None => shared
            .abandoned(&plan)
            .unwrap_or(ConnectOutcome::Disconnected),
    };
    log_ended(&plan.request, outcome);
    outcome
}

/// Keeps the connection, unless a disconnect or the end of the session came first. The checks
/// and the keeping happen under one lock.
fn adopt(shared: &Arc<Shared>, link: Link, plan: &Plan) -> ConnectOutcome {
    let mut state = shared.lock();
    if let Some(outcome) = shared.abandoned(plan) {
        return outcome;
    }
    state.serial = state.serial.wrapping_add(1);
    let feed = Feed {
        shared: Arc::downgrade(shared),
        session: Arc::clone(&shared.session),
        scope: plan.scope.clone(),
        routes: Arc::new(Routes::default()),
        serial: state.serial,
    };
    state.live = Some(live_over(link, feed));
    drop(state);
    ConnectOutcome::Connected
}

fn live_over(link: Link, feed: Feed) -> Live {
    Live {
        serial: feed.serial,
        scope: feed.scope.clone(),
        commands: link.commands,
        routes: Arc::clone(&feed.routes),
        pump: tokio::spawn(pump(link.events, feed)).abort_handle(),
    }
}

/// Reads the connection until it ends, or until the session ends or changes user: the
/// connection is then dropped at once, with no message needed to notice.
async fn pump(mut events: UnboundedReceiver<Event>, feed: Feed) {
    let moved = session_moved(Arc::clone(&feed.session), feed.scope.clone());
    unless(moved, deliver_all(&mut events, &feed)).await;
    feed.routes.clear();
    let ended = feed
        .shared
        .upgrade()
        .and_then(|shared| shared.retire(feed.serial));
    drop(ended);
}

async fn deliver_all(events: &mut UnboundedReceiver<Event>, feed: &Feed) {
    while let Some(Event::Message { topic, payload }) = next_current(events, feed).await {
        feed.routes.deliver(&topic, &payload);
    }
}

/// The next event, or `None` when the connection ended or the session is no longer the one the
/// connection was started for. The scope is read for every message, so none is delivered
/// between the end of the session and the moment the task above notices.
async fn next_current(events: &mut UnboundedReceiver<Event>, feed: &Feed) -> Option<Event> {
    let event = events.recv().await?;
    feed.scope
        .is_current(&feed.session.scope())
        .then_some(event)
}
