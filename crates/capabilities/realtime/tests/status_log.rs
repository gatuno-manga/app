//! The log of the status changes and of the dropped messages (#597). It is its own test binary,
//! so the subscriber it installs for the whole process sees nothing but its own test.
//!
//! No line holds the token, the content of a payload or a topic, which names the user. The
//! subscriber here redacts nothing, so a new line that logs a topic fails the test.

use std::error::Error;
use std::fmt::{Debug, Write as _};
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_realtime::{
    Broker, Config, ConnectFailure, ConnectFuture, Link, Realtime, Remote, Security, Status,
};
use gatuno_session::Session;
use gatuno_testkit::{block_on, signed_in_session};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::{Layer, Registry};

type Failure = Box<dyn Error + Send + Sync>;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const TOPIC: &str = "users/123e4567-e89b-12d3-a456-426614174000/reading-progress";

/// Every event of the process, as one line of `name=value` pairs.
#[derive(Debug, Default)]
struct Lines {
    seen: Mutex<Vec<String>>,
}

struct Line(String);

impl Visit for Line {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        // Writing to a string cannot fail.
        write!(self.0, "{}={value:?} ", field.name()).ok();
    }
}

impl<S: Subscriber> Layer<S> for &'static Lines {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let mut line = Line(String::new());
        event.record(&mut line);
        self.seen
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(line.0);
    }
}

/// The lines logged so far. The first call installs the subscriber.
fn lines() -> Vec<String> {
    static LINES: OnceLock<&'static Lines> = OnceLock::new();
    let lines = LINES.get_or_init(|| {
        let lines: &'static Lines = Box::leak(Box::default());
        // A second subscriber in this binary would be a mistake of the test file.
        tracing::subscriber::set_global_default(Registry::default().with(lines)).ok();
        lines
    });
    let seen = lines.seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.clone()
}

fn ready(reply: Result<Link, ConnectFailure>) -> ConnectFuture {
    Box::pin(async move { reply })
}

/// A client whose first connect is rejected and whose next two are accepted, and the broker's
/// ends of the accepted connections.
fn try_client(session: Arc<Session>, server: &str) -> Result<(Realtime, [Remote; 2]), Failure> {
    let (link, remote) = Link::scripted();
    let (second, again) = Link::scripted();
    let replies = Mutex::new(vec![
        ready(Ok(second)),
        ready(Ok(link)),
        ready(Err(ConnectFailure::Rejected)),
    ]);
    let config = Config::new(session, Some(ServerAddress::new(server)?), "device-1");
    let realtime = Realtime::with_connector(config, move |_request| {
        let next = replies.lock().unwrap_or_else(PoisonError::into_inner).pop();
        next.unwrap_or_else(|| ready(Err(ConnectFailure::Network)))
    });
    Ok((realtime, [remote, again]))
}

/// A first run that the broker rejects and a second that is accepted, a message on a topic
/// nobody subscribed to and a payload the decode function rejects, then
/// a reconnect on which the broker refuses the topic. Returns the token.
async fn work(server: &str, port: u16) -> Result<String, Failure> {
    let origin = ServerOrigin::new(server)?;
    let session = signed_in_session(&origin)?;
    let token = session.access_token_for(&origin).ok_or("no token")?;
    let (realtime, [remote, mut again]) = try_client(session, server)?;
    let broker = Broker::Advertised {
        port,
        security: Security::Tls,
    };
    let mut status = realtime.status();
    realtime.connect(broker);
    status.wait_for(|now| *now == Status::Rejected).await?;
    realtime.connect(broker);
    status.wait_for(|now| *now == Status::Live).await?;
    drop_messages(&realtime, remote).await?;
    again.refuse_next().await;
    status.wait_for(|now| *now == Status::Live).await?;
    realtime.disconnect();
    Ok(token.expose().to_owned())
}

/// Subscribes and has two messages dropped before one arrives, then ends the connection.
async fn drop_messages(realtime: &Realtime, mut remote: Remote) -> Result<(), Failure> {
    let decode = |payload: &[u8]| String::from_utf8(payload.to_vec()).ok();
    let (stream, _granted) = tokio::join!(realtime.subscribe(TOPIC, decode), remote.grant_next());
    let mut stream = stream?;
    remote.deliver("users/other/reading-progress", b"foreign-secret");
    remote.deliver(TOPIC, &[0xff, 0xfe]);
    remote.deliver(TOPIC, b"fine");
    stream.next().await;
    Ok(())
}

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    Ok(block_on(future)?)
}

/// How many lines hold every one of `parts`.
fn holding(seen: &[String], parts: &[&str]) -> usize {
    let holds = |line: &&String| parts.iter().all(|part| line.contains(part));
    seen.iter().filter(holds).count()
}

/// How many lines tell that the status changed to `status` on the host and the port.
fn changes_to(seen: &[String], status: &str) -> usize {
    let parts = [
        "live sync status changed",
        "host=\"status.example\" ",
        "port=28884 ",
        status,
    ];
    holding(seen, &parts)
}

fn check_statuses(seen: &[String]) {
    assert_eq!(changes_to(seen, "status=Connecting"), 3);
    assert_eq!(changes_to(seen, "status=Rejected"), 1);
    assert_eq!(changes_to(seen, "status=Live"), 2);
    assert_eq!(changes_to(seen, "status=Idle"), 1);
}

fn check_drops(seen: &[String], token: &str) {
    let kind = "kind=\"reading-progress\"";
    assert_eq!(holding(seen, &["nobody subscribed to", kind]), 1);
    assert_eq!(holding(seen, &["decode function rejected", kind]), 1);
    assert_eq!(holding(seen, &["the broker refused", kind]), 1);
    assert_eq!(holding(seen, &["users/"]), 0);
    assert_eq!(holding(seen, &[USER]), 0);
    assert_eq!(holding(seen, &[token]), 0);
    assert_eq!(holding(seen, &["foreign-secret"]), 0);
}

#[test]
fn status_changes_and_dropped_messages_are_logged_without_a_token_or_a_payload() {
    lines();
    let token = try_run(work("https://status.example:8443", 28_884))
        .expect("runtime")
        .expect("work");
    let seen = lines();
    check_statuses(&seen);
    check_drops(&seen, &token);
}
