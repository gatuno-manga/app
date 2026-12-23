use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{AbortHandle, JoinSet};

use crate::TestkitError;

/// A TCP server on a random loopback port that speaks no protocol: it waits for the first
/// bytes of each connection, answers with the same fixed bytes and closes.
///
/// It stands for what a client of TLS can meet in place of a TLS server: a server of plain
/// HTTP, or one that ends the handshake with an alert. The server stops when the fixture is
/// dropped.
#[derive(Debug)]
pub struct FixedReplyListener {
    addr: SocketAddr,
    accepting: AbortHandle,
}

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
        let accepting = tokio::spawn(accept(listener, Arc::from(reply.into())));
        Ok(Self {
            addr,
            accepting: accepting.abort_handle(),
        })
    }

    /// The loopback address the server listens on.
    #[must_use]
    pub const fn addr(&self) -> SocketAddr {
        self.addr
    }
}

impl Drop for FixedReplyListener {
    fn drop(&mut self) {
        self.accepting.abort();
    }
}

/// Accepts until the task is aborted or an accept fails. The connections live in the set, so
/// they end with it.
async fn accept(listener: TcpListener, reply: Arc<[u8]>) {
    let mut connections = JoinSet::new();
    while let Ok((stream, _)) = listener.accept().await {
        connections.spawn(serve(stream, Arc::clone(&reply)));
    }
}

/// One connection. The reply goes out once the client has spoken, and the connection is then
/// read to its end: closing it with bytes of the client unread would reset it, and the client
/// could lose the reply to the reset.
async fn serve(mut stream: TcpStream, reply: Arc<[u8]>) {
    if spoke(&mut stream).await && stream.write_all(&reply).await.is_ok() {
        drain(stream).await;
    }
}

/// Whether the client sent more; `false` once it closed or the connection broke.
async fn spoke(stream: &mut TcpStream) -> bool {
    let mut seen = [0_u8; 1024];
    matches!(stream.read(&mut seen).await, Ok(count) if count > 0)
}

async fn drain(mut stream: TcpStream) {
    stream.shutdown().await.ok();
    while spoke(&mut stream).await {}
}
