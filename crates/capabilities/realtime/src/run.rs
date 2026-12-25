//! A run of live sync: what [`Realtime::connect`](crate::Realtime::connect) starts. It makes
//! attempts, waits with a backoff, subscribes again after a reconnect, and keeps the status
//! (#597). One attempt is the code of #378 in the client; this module decides what follows it.
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::RequestScope;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::oneshot;
use tokio::time::{Instant, sleep, timeout};

use crate::client::{
    Plan, Run, Shared, State, adopt, ask, ensure_secure, failed, log_connecting, log_ended, unless,
};
use crate::link::Command;
use crate::outcome::{Broker, ConnectOutcome, SubscribeError};
use crate::status::{CONNECT_TIMEOUT, STABLE_AFTER, Status, backoff, status_of};
use crate::subscription::kind_of;

/// Why a connection that was up ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ended {
    /// The connection broke or the broker closed it.
    Lost,
    /// The session ended or changed user.
    SessionMoved,
}

/// An attempt and, when it kept a connection, the signal of that connection's end.
pub(super) type Attempted = (ConnectOutcome, Option<oneshot::Receiver<Ended>>);

/// The run an attempt belongs to and the session that run is for. The default is no run: a call
/// of `connect_once`, which sets the status for itself and is never stale.
#[derive(Debug, Clone, Default)]
pub(super) struct Context {
    run: Option<u64>,
    expect: Option<RequestScope>,
}

/// What a connect call asks for.
struct Request {
    broker: Broker,
    scope: RequestScope,
}

/// What a run is started with.
struct Start {
    broker: Broker,
    run: u64,
    scope: RequestScope,
    epoch: u64,
}

impl Start {
    fn context(&self) -> Context {
        Context {
            run: Some(self.run),
            expect: Some(self.scope.clone()),
        }
    }
}

pub(super) const fn port_of(broker: Broker) -> Option<u16> {
    match broker {
        Broker::None => None,
        Broker::Advertised { port, .. } => Some(port),
    }
}

/// Starts a run, unless one is going for the current session. See `Realtime::connect`.
pub(super) fn start(shared: &Arc<Shared>, broker: Broker) {
    let scope = shared.session.scope();
    let mut state = shared.lock();
    if going(shared, &state, &scope) {
        return;
    }
    state.run.take().iter().for_each(|stale| stale.task.abort());
    state.timeouts = 0;
    state.port = port_of(broker);
    match preflight(shared, broker, &scope) {
        Ok(()) => spawn(shared, &mut state, Request { broker, scope }),
        Err(status) => publish(shared, &state, status),
    }
    drop(state);
}

fn going(shared: &Shared, state: &State, scope: &RequestScope) -> bool {
    let current = state
        .run
        .as_ref()
        .is_some_and(|run| run.scope.is_current(scope));
    current && matches!(*shared.status.borrow(), Status::Connecting | Status::Live)
}

fn spawn(shared: &Arc<Shared>, state: &mut State, request: Request) {
    state.run_serial = state.run_serial.wrapping_add(1);
    let scope = request.scope;
    let start = Start {
        broker: request.broker,
        run: state.run_serial,
        scope: scope.clone(),
        epoch: *shared.epoch.borrow(),
    };
    publish(shared, state, Status::Connecting);
    let task = tokio::spawn(supervise(Arc::clone(shared), start));
    state.run = Some(Run {
        serial: state.run_serial,
        scope,
        task: task.abort_handle(),
    });
}

/// What a connect call settles without an attempt, as a status.
fn preflight(shared: &Shared, broker: Broker, scope: &RequestScope) -> Result<(), Status> {
    let Broker::Advertised { security, .. } = broker else {
        return Err(Status::NoBroker);
    };
    let endpoint = shared.endpoint().ok_or(Status::Idle)?;
    scope.user_id().ok_or(Status::Idle)?;
    ensure_secure(endpoint.scheme, security).map_err(|outcome| status_of(outcome, 0))
}

/// Sets the status and logs a change with the host and the port, never the token. The caller
/// holds the state, so a change and the run it belongs to cannot interleave.
pub(super) fn publish(shared: &Shared, state: &State, status: Status) {
    let changed = shared
        .status
        .send_if_modified(|current| std::mem::replace(current, status) != status);
    if changed {
        log_status(shared, state, status);
    }
}

fn log_status(shared: &Shared, state: &State, status: Status) {
    let host = shared.endpoint().map(|endpoint| endpoint.host);
    tracing::info!(host, port = state.port, ?status, "live sync status changed");
}

fn is_current(state: &State, run: Option<u64>) -> bool {
    let held = |serial| state.run.as_ref().is_some_and(|held| held.serial == serial);
    run.is_none_or(held)
}

/// Sets the status for the run of `context`, unless a disconnect or a newer run made it stale.
fn publish_for(shared: &Shared, context: &Context, status: Status) {
    let state = shared.lock();
    if is_current(&state, context.run) {
        publish(shared, &state, status);
    }
}

/// Counts the consecutive timeouts, sets the status an attempt left and returns it.
fn settle(shared: &Shared, context: &Context, outcome: ConnectOutcome) -> Status {
    let mut state = shared.lock();
    let current = is_current(&state, context.run);
    if current {
        state.timeouts = match outcome {
            ConnectOutcome::TimedOut => state.timeouts.saturating_add(1),
            _ => 0,
        };
    }
    let status = status_of(outcome, state.timeouts);
    if current {
        publish(shared, &state, status);
    }
    drop(state);
    status
}

/// A run that stops by itself becomes "idle". When its session ended or changed user, the
/// topics of that user end with it.
fn stop(shared: &Shared, start: &Start) {
    let state = shared.lock();
    if is_current(&state, Some(start.run)) {
        end_topics_of(shared, &start.scope);
        publish(shared, &state, Status::Idle);
    }
    drop(state);
}

fn end_topics_of(shared: &Shared, scope: &RequestScope) {
    if !scope.is_current(&shared.session.scope()) {
        shared.routes.clear();
    }
}

/// Plans and makes one attempt, after the one before it. An attempt for another session than
/// the one of the run is not made.
pub(super) async fn attempt_in(
    shared: &Arc<Shared>,
    broker: Broker,
    context: &Context,
) -> Attempted {
    let _turn = shared.attempts.lock().await;
    let expected = |plan: Plan| match &context.expect {
        Some(scope) if !scope.is_current(&plan.scope) => Err(ConnectOutcome::NoSession),
        _ => Ok(plan),
    };
    match shared.plan(broker).and_then(expected) {
        Ok(plan) => attempt(shared, plan, context).await,
        Err(settled) => (settle_without_link(shared, context, settled), None),
    }
}

fn settle_without_link(
    shared: &Shared,
    context: &Context,
    outcome: ConnectOutcome,
) -> ConnectOutcome {
    settle(shared, context, outcome);
    outcome
}

/// One attempt, with its log lines and its status. A disconnect or the end of the session
/// drops the connect where it stands; no answer within the connect timeout ends it.
async fn attempt(shared: &Arc<Shared>, plan: Plan, context: &Context) -> Attempted {
    publish_for(shared, context, Status::Connecting);
    log_connecting(&plan.request);
    let (outcome, ended) = connect_phase(shared, &plan).await;
    let outcome = match ended {
        Some(_) => resubscribe(shared, &plan).await,
        None => outcome,
    };
    settle(shared, context, outcome);
    log_ended(&plan.request, outcome);
    let kept = ended.filter(|_| outcome == ConnectOutcome::Connected);
    (outcome, kept)
}

async fn connect_phase(shared: &Arc<Shared>, plan: &Plan) -> Attempted {
    let connect = timeout(
        CONNECT_TIMEOUT,
        shared.connector.connect(plan.request.clone()),
    );
    match unless(shared.unwanted(plan), connect).await {
        Some(Ok(Ok(link))) => adopt(shared, link, plan),
        Some(Ok(Err(failure))) => (failed(shared, failure, plan).await, None),
        Some(Err(_elapsed)) => (unwanted_or(shared, plan, ConnectOutcome::TimedOut), None),
        None => (
            unwanted_or(shared, plan, ConnectOutcome::Disconnected),
            None,
        ),
    }
}

fn unwanted_or(shared: &Shared, plan: &Plan, outcome: ConnectOutcome) -> ConnectOutcome {
    shared.abandoned(plan).unwrap_or(outcome)
}

/// Subscribes again, on a connection just made, to the topics of the one that was lost. A topic
/// the broker now refuses ends its stream. A connection that cannot be completed is closed and
/// the attempt counts as a network error.
async fn resubscribe(shared: &Arc<Shared>, plan: &Plan) -> ConnectOutcome {
    let topics = shared.routes.topics();
    let Some((commands, serial)) = shared.live_parts().filter(|_| !topics.is_empty()) else {
        return unwanted_or(shared, plan, ConnectOutcome::Connected);
    };
    let all = timeout(CONNECT_TIMEOUT, ask_all(shared, &commands, &topics));
    let done = unless(shared.unwanted(plan), all).await;
    if matches!(done, Some(Ok(Ok(())))) {
        return ConnectOutcome::Connected;
    }
    drop(commands);
    drop(shared.retire(serial));
    unwanted_or(shared, plan, ConnectOutcome::NetworkError)
}

/// The first error when the connection ended before the broker answered each.
async fn ask_all(
    shared: &Shared,
    commands: &UnboundedSender<Command>,
    topics: &[String],
) -> Result<(), SubscribeError> {
    for topic in topics {
        ask_one(shared, commands, topic).await?;
    }
    Ok(())
}

/// A refusal is not an error here: the topic is dropped and the others go on.
async fn ask_one(
    shared: &Shared,
    commands: &UnboundedSender<Command>,
    topic: &str,
) -> Result<(), SubscribeError> {
    let answer = ask(commands.clone(), topic).await;
    answer.or_else(|error| forgive_refusal(shared, topic, error))
}

fn forgive_refusal(
    shared: &Shared,
    topic: &str,
    error: SubscribeError,
) -> Result<(), SubscribeError> {
    match error {
        SubscribeError::Refused => Ok(()).inspect(|()| refused_on_reconnect(shared, topic)),
        other => Err(other),
    }
}

fn refused_on_reconnect(shared: &Shared, topic: &str) {
    let kind = kind_of(topic);
    tracing::warn!(kind, "the broker refused a subscription on reconnect");
    shared.routes.drop_topic(topic);
}

/// What the run does after a round.
enum Verdict {
    /// Wait the backoff of this step, then attempt again.
    Retry(u32),
    /// A status that makes no attempt until the next connect call.
    Done,
    /// A disconnect, or the end of the session: the run ends and the status is "idle".
    Stop,
}

/// Keeps the run going after the connect call: attempts, waits and retries, until a status that
/// makes none, a disconnect, or the end of the session it was started for.
async fn supervise(shared: Arc<Shared>, start: Start) {
    let mut step = 0_u32;
    loop {
        match round(&shared, &start, step).await {
            Verdict::Retry(next) => step = next,
            Verdict::Done => return,
            Verdict::Stop => return stop(&shared, &start),
        }
    }
}

/// One attempt and the wait after it.
async fn round(shared: &Arc<Shared>, start: &Start, step: u32) -> Verdict {
    let (outcome, ended) = attempt_in(shared, start.broker, &start.context()).await;
    let status = status_of(outcome, shared.lock().timeouts);
    let verdict = match ended {
        Some(ended) => link_verdict(shared, start, (ended, step)).await,
        None => status_verdict(status, step),
    };
    match verdict {
        Verdict::Retry(next) => pause(shared, start, next).await,
        over => over,
    }
}

const fn status_verdict(status: Status, step: u32) -> Verdict {
    match status {
        Status::Connecting => Verdict::Retry(step),
        Status::Idle => Verdict::Stop,
        _ => Verdict::Done,
    }
}

/// Waits for the end of a connection that is up. A lost one that had stayed up for
/// [`STABLE_AFTER`] is retried from the first delay; a shorter one carries the backoff step on,
/// so a broker that accepts and drops at once is not retried every second (#700).
async fn link_verdict(
    shared: &Shared,
    start: &Start,
    held: (oneshot::Receiver<Ended>, u32),
) -> Verdict {
    let (ended, step) = held;
    let up_since = Instant::now();
    let unwanted = shared.unwanted_since(start.epoch, &start.scope);
    match unless(unwanted, ended).await {
        Some(Ok(Ended::Lost)) => lost(shared, start, retry_step(step, up_since.elapsed())),
        _ => Verdict::Stop,
    }
}

/// The step the retry after a lost connection starts from.
fn retry_step(step: u32, stayed_up: Duration) -> u32 {
    if stayed_up >= STABLE_AFTER { 0 } else { step }
}

fn lost(shared: &Shared, start: &Start, step: u32) -> Verdict {
    publish_for(shared, &start.context(), Status::Connecting);
    Verdict::Retry(step)
}

/// The backoff wait of `step`, cut short by a disconnect or the end of the session.
async fn pause(shared: &Shared, start: &Start, step: u32) -> Verdict {
    let unwanted = shared.unwanted_since(start.epoch, &start.scope);
    match unless(unwanted, sleep(backoff(step))).await {
        Some(()) => Verdict::Retry(step.saturating_add(1)),
        None => Verdict::Stop,
    }
}
