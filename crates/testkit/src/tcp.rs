use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex as AsyncMutex;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::{AbortHandle, JoinSet};
use tokio::time::timeout;

use socket2::{Domain, Protocol, SockAddr, Socket, Type};

use crate::TestkitError;

fn not_inet() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::Unsupported, "not an inet address")
}

/// A loopback port that refuses every connection for as long as the fixture lives.
///
/// The socket is bound and never listens: on Linux a connection to it is refused, and the
/// system cannot hand the port to another server in the meantime. Binding, reading the port,
/// dropping the socket and then using the port leaves a window in which a parallel test can be
/// given it (#687).
#[derive(Debug)]
pub struct RefusedPort {
    addr: SocketAddr,
    socket: Socket,
}

impl RefusedPort {
    /// Binds a random loopback port without listening on it.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the socket cannot be created or bound.
    pub fn bind() -> Result<Self, TestkitError> {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
        Self::take(socket, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
    }

    /// Binds `addr`, the port of a server that just stopped: closed connections of it do not
    /// stand in the way, a socket that still listens does.
    pub(crate) fn bind_to(addr: SocketAddr) -> Result<Self, TestkitError> {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
        socket.set_reuse_address(true)?;
        Self::take(socket, addr)
    }

    fn take(socket: Socket, addr: SocketAddr) -> Result<Self, TestkitError> {
        socket.bind(&SockAddr::from(addr))?;
        let addr = socket.local_addr()?.as_socket().ok_or_else(not_inet)?;
        Ok(Self { addr, socket })
    }

    /// Starts listening on the port, for a server that "comes back" at the address a client
    /// already holds. The port is never free in between.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the socket cannot listen.
    pub fn into_listener(self) -> Result<std::net::TcpListener, TestkitError> {
        // The connections inherit it, so that `bind_to` can take the port after them.
        self.socket.set_reuse_address(true)?;
        self.socket.listen(128)?;
        self.socket.set_nonblocking(true)?;
        Ok(self.socket.into())
    }

    /// The loopback address that refuses connections.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The address as a base URI such as `http://127.0.0.1:41234`.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("http://{}", self.addr)
    }
}

/// A loopback port whose server is gone without a word: a request to it is neither refused nor
/// answered, and only a timeout ends it (#829).
#[derive(Debug)]
pub struct SilentPort {
    /// The port, listening.
    port: RefusedPort,
    /// The connections that fill the queue of [`SilentPort::deaf`].
    _waiting: Vec<std::net::TcpStream>,
}

/// How long a connection of [`SilentPort::deaf`] may take before it counts as dropped. A loopback
/// connection opens in far less.
const DROPPED_AFTER: Duration = Duration::from_millis(200);

impl SilentPort {
    /// A port that drops connections, as a server on a network the device left does: the queue of
    /// the listener is full, so the system ignores every new handshake.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the port cannot listen.
    pub fn deaf(port: RefusedPort) -> Result<Self, TestkitError> {
        let silent = Self::listening(port, 0)?;
        let addr = silent.port.addr;
        let open = || std::net::TcpStream::connect_timeout(&addr, DROPPED_AFTER).ok();
        let waiting = std::iter::from_fn(open).collect();
        Ok(Self {
            _waiting: waiting,
            ..silent
        })
    }

    /// A port that opens connections and then says nothing, as a server that hangs does.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the port cannot listen.
    pub fn mute(port: RefusedPort) -> Result<Self, TestkitError> {
        Self::listening(port, 128)
    }

    fn listening(port: RefusedPort, queue: i32) -> Result<Self, TestkitError> {
        port.socket.set_reuse_address(true)?;
        port.socket.listen(queue)?;
        Ok(Self {
            port,
            _waiting: Vec::new(),
        })
    }

    /// The port back, refusing connections: [`crate::HttpMock::start_on`] puts a server on it.
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the port cannot be taken again.
    pub fn release(self) -> Result<RefusedPort, TestkitError> {
        let addr = self.port.addr;
        drop(self);
        RefusedPort::bind_to(addr)
    }

    /// The address as a base URI such as `http://127.0.0.1:41234`.
    #[must_use]
    pub fn uri(&self) -> String {
        self.port.uri()
    }
}

/// A TCP server on a random loopback port that speaks no protocol: it waits for the first
/// bytes of each connection, answers with the same fixed bytes and closes.
///
/// It stands for what a client of TLS can meet in place of a TLS server: a server of plain
/// HTTP, or one that ends the handshake with an alert. The server stops when the fixture is
/// dropped.
#[derive(Debug)]
pub struct FixedReplyListener {
    addr: SocketAddr,
    answers: AsyncMutex<UnboundedReceiver<Vec<u8>>>,
    accepting: AbortHandle,
}

/// How long [`FixedReplyListener::answered`] waits. It guards a broken test against a hang; a
/// test that passes never waits this long.
const ANSWER_GUARD: Duration = Duration::from_secs(10);

impl FixedReplyListener {
    /// Starts the server; every connection is answered with `reply`.
    ///
    /// It runs on the current tokio runtime, so call it inside [`crate::block_on`].
    ///
    /// # Errors
    ///
    /// Returns [`TestkitError::IoFailure`] when the port cannot be bound.
    pub async fn start(reply: impl Into<Vec<u8>>) -> Result<Self, TestkitError> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let addr = listener.local_addr()?;
        let (answered, answers) = unbounded_channel();
        let accepting = tokio::spawn(accept(listener, Arc::from(reply.into()), answered));
        Ok(Self {
            addr,
            answers: AsyncMutex::new(answers),
            accepting: accepting.abort_handle(),
        })
    }

    /// The loopback address the server listens on.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// The next connection that was sent the whole reply, as the first bytes its client sent
    /// (at most 1024). It waits for one, so call it after the client reported its failure.
    /// `None` when none came.
    pub async fn answered(&self) -> Option<Vec<u8>> {
        let mut answers = self.answers.lock().await;
        timeout(ANSWER_GUARD, answers.recv()).await.ok().flatten()
    }
}

impl Drop for FixedReplyListener {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

/// Accepts until the task is aborted or an accept fails. The connections live in the set, so
/// they end with it.
async fn accept(listener: TcpListener, reply: Arc<[u8]>, answered: UnboundedSender<Vec<u8>>) {
    let mut connections = JoinSet::new();
    while let Ok((stream, _)) = listener.accept().await {
        connections.spawn(serve(stream, Arc::clone(&reply), answered.clone()));
    }
}

/// One connection. The reply goes out once the client has spoken, and the connection is then
/// read to its end: closing it with bytes of the client unread would reset it, and the client
/// could lose the reply to the reset.
async fn serve(mut stream: TcpStream, reply: Arc<[u8]>, answered: UnboundedSender<Vec<u8>>) {
    let first = heard(&mut stream).await;
    if first.is_empty() || stream.write_all(&reply).await.is_err() {
        return;
    }
    // The receiver lives as long as the fixture; a send after it is gone has no reader.
    answered.send(first).ok();
    stream.shutdown().await.ok();
    while !heard(&mut stream).await.is_empty() {}
}

/// What the client sent next, up to 1024 bytes; empty once it closed or the connection broke.
async fn heard(stream: &mut TcpStream) -> Vec<u8> {
    let mut seen = vec![0_u8; 1024];
    let count = stream.read(&mut seen).await.unwrap_or(0);
    seen.truncate(count);
    seen
}
