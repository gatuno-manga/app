//! The files of the server, through the one HTTP client.

use std::sync::Arc;
use std::time::Duration;

use gatuno_http::{Download, Http, HttpError};

use crate::domain::{Body, ByteCount, FetchFailure, Incoming, Network, PortFuture};

/// How long sending the request for a file may take: a `GET` with no body.
const SEND: Duration = Duration::from_secs(1);

/// The server's files over `gatuno-http`.
///
/// A file is read chunk by chunk, never held whole, and its bytes are the ones the server sent
/// (nothing is decoded). The files are in public storage, so a request carries no credentials.
#[derive(Debug, Clone)]
pub struct HttpNetwork {
    http: Arc<Http>,
}

impl HttpNetwork {
    /// The network over the client.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }

    async fn request(&self, url: &str, receive: Duration) -> Result<Incoming, FetchFailure> {
        let download = self
            .http
            .get(url)
            .bare()
            .timeouts(SEND, receive)
            .send_stream()
            .await
            .map_err(refusal)?;
        Ok(Incoming {
            declared: declared(&download),
            body: Box::new(Streamed { download }),
        })
    }
}

/// The `Content-Length` of the response, when it has a valid one.
fn declared(download: &Download) -> Option<ByteCount> {
    let value = download.headers().get("content-length")?;
    let length = value.to_str().ok()?.trim().parse::<u64>().ok()?;
    Some(ByteCount::new(length))
}

const fn refusal(error: HttpError) -> FetchFailure {
    match error {
        HttpError::Offline => FetchFailure::Offline,
        HttpError::Transient => FetchFailure::TimedOut,
        HttpError::Status { status: 404, .. } => FetchFailure::NotFound,
        HttpError::Status {
            status: 429 | 500..=599,
            ..
        } => FetchFailure::Server,
        HttpError::SessionEnded | HttpError::Stale => FetchFailure::SessionEnded,
        _ => FetchFailure::Unknown,
    }
}

impl Network for HttpNetwork {
    fn open<'port>(
        &'port self,
        url: &'port str,
        receive: Duration,
    ) -> PortFuture<'port, Result<Incoming, FetchFailure>> {
        Box::pin(self.request(url, receive))
    }
}

#[derive(Debug)]
struct Streamed {
    download: Download,
}

impl Streamed {
    async fn chunk(&mut self) -> Result<Option<Vec<u8>>, FetchFailure> {
        let chunk = self.download.chunk().await.map_err(refusal)?;
        Ok(chunk.map(|bytes| bytes.to_vec()))
    }
}

impl Body for Streamed {
    fn next(&mut self) -> PortFuture<'_, Result<Option<Vec<u8>>, FetchFailure>> {
        Box::pin(self.chunk())
    }
}
