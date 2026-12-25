//! A scripted raw HTTP server, for what `wiremock` cannot do: a body that stops half way, one
//! with no `Content-Length`, and the headers a server saw.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::sync::{Arc, Mutex};

use gatuno_core::ServerAddress;
use gatuno_http::{Config, Http};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::FakeSecretStore;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;

/// What the server does with a connection.
#[derive(Debug, Clone)]
pub struct Script {
    /// The bytes sent first: the status line, the headers and the start of the body.
    pub first: Vec<u8>,
    /// What is sent after `go` is notified; `None` holds the connection open until the end of
    /// the test.
    pub then: Option<Vec<u8>>,
}

/// A running raw server.
#[derive(Debug)]
pub struct Raw {
    /// Its address.
    pub address: String,
    /// The head of every request it got.
    pub heads: Arc<Mutex<Vec<String>>>,
    /// Notified when `first` was written.
    pub sent: Arc<Notify>,
}

/// `first` with the header that says what the server does: one answer per connection. Without it
/// the client keeps the connection of its start probe, and a request sent on it as the server
/// closes it fails.
fn one_answer(first: &[u8]) -> Vec<u8> {
    let status = first
        .iter()
        .position(|byte| *byte == b'\n')
        .expect("status");
    let (line, rest) = first.split_at(status.saturating_add(1));
    [line, b"connection: close\r\n", rest].concat()
}

/// Starts a server that answers every connection with `script`.
pub async fn serve(mut script: Script) -> Raw {
    script.first = one_answer(&script.first);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("port");
    let address = format!("http://{}", listener.local_addr().expect("address"));
    let heads: Arc<Mutex<Vec<String>>> = Arc::default();
    let sent = Arc::new(Notify::new());
    let (seen, told) = (Arc::clone(&heads), Arc::clone(&sent));
    tokio::spawn(accepting(listener, script, (seen, told)));
    Raw {
        address,
        heads,
        sent,
    }
}

type Shared = (Arc<Mutex<Vec<String>>>, Arc<Notify>);

async fn accepting(listener: TcpListener, script: Script, shared: Shared) {
    while let Ok((stream, _)) = listener.accept().await {
        tokio::spawn(answer(stream, script.clone(), shared.clone()));
    }
}

/// The request head, up to the empty line.
async fn read_head(stream: &mut TcpStream) -> Option<Vec<u8>> {
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        stream.read_exact(&mut byte).await.ok()?;
        head.extend_from_slice(&byte);
    }
    Some(head)
}

async fn answer(mut stream: TcpStream, script: Script, (seen, told): Shared) {
    let Some(head) = read_head(&mut stream).await else {
        return;
    };
    seen.lock()
        .expect("lock")
        .push(String::from_utf8_lossy(&head).to_lowercase());
    if stream.write_all(&script.first).await.is_err() {
        return;
    }
    told.notify_one();
    match script.then {
        Some(rest) => stream.write_all(&rest).await.unwrap_or_default(),
        None => std::future::pending::<()>().await,
    }
}

/// A client whose server is `address`, signed out.
pub fn client(address: &str) -> Arc<Http> {
    let address = ServerAddress::new(address).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &TestAuth::SignedOut);
    let config = Config::new(
        Arc::new(session.expect("session")),
        Some(address),
        "device-1",
    );
    Arc::new(Http::build(config).expect("client"))
}
