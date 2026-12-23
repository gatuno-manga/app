//! `SYNC-G8`: the log line of a connect names the host and the port the client uses, and no
//! line holds the token. This file is its own test binary, so the subscriber it installs for
//! the whole process sees nothing but its own tests.

use std::error::Error;
use std::fmt::{Debug, Write as _};
use std::future::Future;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use gatuno_core::{ServerAddress, ServerOrigin};
use gatuno_realtime::{
    Broker, Config, ConnectFailure, ConnectFuture, ConnectOutcome, Link, Realtime, Remote, Security,
};
use gatuno_session::Session;
use gatuno_testkit::{block_on, signed_in_session};
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::{Layer, Registry};

type Failure = Box<dyn Error + Send + Sync>;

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

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Failure> {
    Ok(block_on(future)?)
}

fn ready(reply: Result<Link, ConnectFailure>) -> ConnectFuture {
    Box::pin(async move { reply })
}

/// A client whose first connect is rejected and whose second is accepted, and the broker's end
/// of the accepted connection.
fn try_client(session: Arc<Session>, server: &str) -> Result<(Realtime, Remote), Failure> {
    let (link, remote) = Link::scripted();
    let replies = Mutex::new(vec![ready(Ok(link)), ready(Err(ConnectFailure::Rejected))]);
    let config = Config::new(session, Some(ServerAddress::new(server)?), "device-1");
    let realtime = Realtime::with_connector(config, move |_request| {
        let next = replies.lock().unwrap_or_else(PoisonError::into_inner).pop();
        next.unwrap_or_else(|| ready(Err(ConnectFailure::Network)))
    });
    Ok((realtime, remote))
}

/// Connects a signed-in client of `server` to the advertised `port`, once rejected and once
/// accepted, subscribes and disconnects. Returns the outcomes and the token of the session.
async fn work(server: &str, port: u16) -> Result<(Vec<ConnectOutcome>, String), Failure> {
    let origin = ServerOrigin::new(server)?;
    let session = signed_in_session(&origin)?;
    let token = session.access_token_for(&origin).ok_or("no token")?;
    let (realtime, mut remote) = try_client(session, server)?;
    let security = Security::Tls;
    let broker = Broker::Advertised { port, security };
    let outcomes = vec![
        realtime.connect_once(broker).await,
        realtime.connect_once(broker).await,
    ];
    let decode = |payload: &[u8]| Some(payload.to_vec());
    let (stream, _granted) = tokio::join!(realtime.subscribe(TOPIC, decode), remote.grant_next());
    drop(stream?);
    realtime.disconnect();
    Ok((outcomes, token.expose().to_owned()))
}

/// How many lines hold every one of `parts`.
fn holding(seen: &[String], parts: &[&str]) -> usize {
    let holds = |line: &&String| parts.iter().all(|part| line.contains(part));
    seen.iter().filter(holds).count()
}

const HOST: &str = "host=sync-g8.example ";
const PORT: &str = "port=18884 ";

/// How many lines show, in this order: a connect; a connect with the host and the port of the
/// broker; the rejected end and the accepted end, each with the host and the port; the
/// disconnect; the token; the port of the api.
fn counts(seen: &[String], token: &str) -> [usize; 7] {
    [
        holding(seen, &["connecting to the broker"]),
        holding(seen, &["connecting to the broker", HOST, PORT]),
        holding(seen, &["outcome=Rejected", HOST, PORT]),
        holding(seen, &["outcome=Connected", HOST, PORT]),
        holding(seen, &["disconnected"]),
        holding(seen, &[token]),
        holding(seen, &["8443"]),
    ]
}

#[test]
fn the_log_of_a_connect_names_the_host_and_the_port_and_never_the_token() {
    lines();
    let (outcomes, token) = try_run(work("https://sync-g8.example:8443", 18_884))
        .expect("runtime")
        .expect("work");
    let seen = lines();

    assert_eq!(
        outcomes,
        [ConnectOutcome::Rejected, ConnectOutcome::Connected]
    );
    assert_eq!(counts(&seen, &token), [2, 2, 1, 1, 1, 0, 0]);
}
