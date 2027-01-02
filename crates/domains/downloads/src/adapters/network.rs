//! The files of the server, through the one HTTP client.

use std::sync::Arc;
use std::time::Duration;

use gatuno_http::{Download, Http, HttpError, RequestBuilder};

use crate::domain::{
    Asked, Body, ByteCount, Coding, FetchFailure, Head, Incoming, Modified, Network, PortFuture,
    Portion, Saved, Span, Validator,
};

/// How long sending the request for a file may take: a `GET` with no body.
const SEND: Duration = Duration::from_secs(1);

/// The coding that is none.
const IDENTITY: &str = "identity";

/// The server's files over `gatuno-http`.
///
/// A file is read chunk by chunk, never held whole, and its bytes are the ones the server sent
/// (nothing is decoded). It asks for them uncompressed, since the validator and the ranges of a
/// compressed form are of that form. The files are in public storage, so a request carries no
/// credentials.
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

    async fn request(
        &self,
        Asked { url, saved }: Asked<'_>,
        receive: Duration,
    ) -> Result<Incoming, FetchFailure> {
        let request = self
            .http
            .get(url)
            .bare()
            .header("accept-encoding", IDENTITY)
            .timeouts(SEND, receive);
        let sent = after(request, saved).send_stream().await;
        let download = sent.map_err(refusal)?;
        Ok(Incoming {
            head: head_of(&download),
            body: Box::new(Streamed { download }),
        })
    }
}

/// The request for the bytes after the saved ones, of the version they are of.
fn after<'client>(
    request: RequestBuilder<'client>,
    saved: Option<&Saved>,
) -> RequestBuilder<'client> {
    match saved {
        Some(saved) => request
            .header("range", &format!("bytes={}-", saved.length.get()))
            .header("if-range", saved.version.validator.as_text()),
        None => request,
    }
}

fn head_of(download: &Download) -> Head {
    let text = |name: &str| download.headers().get(name)?.to_str().ok();
    let length = text("content-length").and_then(|value| value.trim().parse().ok());
    let coded = download.headers().get("content-encoding");
    let plain = coded.is_none_or(|value| value == IDENTITY);
    // A tag that is no text is there all the same, and says nothing this side can repeat.
    let tag = download.headers().get("etag");
    let tag = tag.map(|value| value.to_str().unwrap_or_default());
    let modified = modified(text("last-modified"), text("date"));
    Head {
        declared: length.map(ByteCount::new),
        portion: portion(download.status().as_u16(), text("content-range")),
        media: text("content-type").map(str::to_owned),
        validator: Validator::of(tag, modified.as_ref()),
        coding: if plain {
            Coding::Identity
        } else {
            Coding::Encoded
        },
    }
}

fn modified<'head>(text: Option<&'head str>, date: Option<&str>) -> Option<Modified<'head>> {
    let text = text?;
    Some(Modified {
        text,
        moment: httpdate::parse_http_date(text).ok()?,
        answered: httpdate::parse_http_date(date?).ok()?,
    })
}

fn portion(status: u16, range: Option<&str>) -> Portion {
    match status {
        206 => range
            .and_then(Span::parse)
            .map_or(Portion::Unknown, Portion::Span),
        _ => Portion::Whole,
    }
}

const fn refusal(error: HttpError) -> FetchFailure {
    match error {
        HttpError::Offline => FetchFailure::Offline,
        HttpError::Transient => FetchFailure::TimedOut,
        HttpError::Status { status: 404, .. } => FetchFailure::NotFound,
        HttpError::Status { status: 416, .. } => FetchFailure::NoSuchPart,
        HttpError::Status {
            status: 429, wait, ..
        } => FetchFailure::TooMany(wait),
        HttpError::Status {
            status: 500..=599, ..
        } => FetchFailure::Server,
        HttpError::Status { .. } => FetchFailure::Refused,
        HttpError::SessionEnded | HttpError::Stale => FetchFailure::SessionEnded,
        _ => FetchFailure::Unknown,
    }
}

impl Network for HttpNetwork {
    fn open<'port>(
        &'port self,
        asked: Asked<'port>,
        receive: Duration,
    ) -> PortFuture<'port, Result<Incoming, FetchFailure>> {
        Box::pin(self.request(asked, receive))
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
