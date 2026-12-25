//! The read-through helper: network first, the cache when the server does not answer (#374).
//!
//! The caller supplies the fetch, the cache read and the cache write, so the helper holds no
//! table and needs no edge to `gatuno-http`: it knows the server as a [`ServerPresence`].
//!
//! "Does not answer" is decided here and nowhere else (#829). A request that timed out keeps its
//! own code, [`ErrorCode::Transient`], because a write that timed out may have reached the server;
//! only a read can fall back.

use std::future::Future;

use gatuno_core::{Ask, ErrorCode, ServerPresence};
use thiserror::Error;

use crate::StoreError;

/// An error that carries a shared [`ErrorCode`], so the helper can tell the offline failure
/// from every other one.
pub trait HasErrorCode {
    /// The shared code of this error.
    fn error_code(&self) -> ErrorCode;
}

impl HasErrorCode for ErrorCode {
    fn error_code(&self) -> ErrorCode {
        *self
    }
}

/// Where a returned value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// Fetched from the server just now.
    Network,
    /// Read from the cache because the server did not answer, or is known to be away.
    Cache,
}

/// A value and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read<T> {
    /// The value.
    pub value: T,
    /// Where it came from.
    pub source: Source,
    /// Whether the value was saved to the cache.
    pub cache: CacheWrite,
}

/// What happened to the cache write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheWrite {
    /// The value was saved, or no write was due (it came from the cache).
    Done,
    /// The fetch succeeded but saving it failed. The value is still good.
    Failed,
}

/// Why [`read_through`] returned no value.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ReadError<E> {
    /// The server is away, and nothing is cached to answer from (the typed offline error,
    /// [`ErrorCode::Offline`]).
    #[error("offline and nothing is cached")]
    Offline,
    /// The fetch failed for another reason, returned as it came: the server answered with an
    /// error, or it is there and this one request timed out with nothing cached.
    #[error("the fetch failed")]
    Failed(E),
}

/// Fetches, and falls back to the cache when the server does not answer.
///
/// - While `server` is known to be away and `ask` is [`Ask::Saved`], a cached value is the answer
///   at once, with no fetch. With nothing cached the fetch runs all the same: the server may be
///   back.
/// - A fetch that could not connect or timed out ([`ErrorCode::Offline`],
///   [`ErrorCode::Transient`]) is answered from the cache.
/// - With nothing cached a timeout says little: one slow route times out too. So the helper waits
///   for the server to be checked ([`ServerPresence::confirm_away`]) and answers
///   [`ReadError::Offline`] only when it is away.
/// - Any other failure is returned as it came: the server answered, and old data would hide it.
///
/// A successful fetch is written with the second function of `cache`; a failed write does not lose
/// the value (see [`Read::cache`]). No failure path writes. A cache that cannot be read counts as
/// nothing cached.
///
/// # Errors
///
/// [`ReadError::Offline`] when the server is away with nothing cached; [`ReadError::Failed`] with
/// the fetch error for any other failure.
pub async fn read_through<S, T, E, F, Fut, R, W>(
    (server, ask): (&S, Ask),
    fetch: F,
    (read_cache, write_cache): (R, W),
) -> Result<Read<T>, ReadError<E>>
where
    S: ServerPresence,
    E: HasErrorCode,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, E>>,
    R: Fn() -> Result<Option<T>, StoreError>,
    W: FnOnce(&T) -> Result<(), StoreError>,
{
    if ask == Ask::Saved
        && server.is_away()
        && let Some(saved) = cached(&read_cache)
    {
        return Ok(saved);
    }
    let error = match fetch().await {
        Ok(value) => return Ok(fresh(value, write_cache)),
        Err(error) => error,
    };
    if !is_silence(error.error_code()) {
        return Err(ReadError::Failed(error));
    }
    let saved = (ask != Ask::ServerOnly)
        .then(|| cached(&read_cache))
        .flatten();
    match saved {
        Some(saved) => Ok(saved),
        None => Err(missed(server, error).await),
    }
}

/// Whether a failed fetch got no answer from the server.
const fn is_silence(code: ErrorCode) -> bool {
    matches!(code, ErrorCode::Offline | ErrorCode::Transient)
}

/// Why there is no value when the server gave no answer and nothing is cached.
async fn missed<S, E>(server: &S, error: E) -> ReadError<E>
where
    S: ServerPresence,
    E: HasErrorCode,
{
    if error.error_code() == ErrorCode::Offline || server.confirm_away().await {
        ReadError::Offline
    } else {
        ReadError::Failed(error)
    }
}

fn fresh<T, W>(value: T, write_cache: W) -> Read<T>
where
    W: FnOnce(&T) -> Result<(), StoreError>,
{
    let cache = write_cache(&value).map_or(CacheWrite::Failed, |()| CacheWrite::Done);
    Read {
        value,
        source: Source::Network,
        cache,
    }
}

fn cached<T, R>(read_cache: &R) -> Option<Read<T>>
where
    R: Fn() -> Result<Option<T>, StoreError>,
{
    let value = read_cache().ok().flatten()?;
    Some(Read {
        value,
        source: Source::Cache,
        cache: CacheWrite::Done,
    })
}
