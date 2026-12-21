//! The read-through helper: network first, the cache when offline (#374).
//!
//! The caller supplies the fetch, the cache read and the cache write, so the helper holds no
//! table and needs no edge to `gatuno-http`.

use std::future::Future;

use gatuno_core::ErrorCode;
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
    /// Read from the cache because the server could not be reached.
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
    /// Offline, and nothing is cached to answer from (the typed offline error,
    /// [`ErrorCode::Offline`]).
    #[error("offline and nothing is cached")]
    Offline,
    /// The fetch failed for another reason. It is returned as it came, never replaced by
    /// cached data.
    #[error("the fetch failed")]
    Failed(E),
}

/// Fetches, and falls back to the cache only when the fetch fails as offline.
///
/// A successful fetch is written with `write_cache`; a failed write does not lose the value
/// (see [`Read::cache`]). No failure path writes. A failing `read_cache` while
/// offline counts as nothing cached.
///
/// # Errors
///
/// [`ReadError::Offline`] when offline with nothing cached; [`ReadError::Failed`] with the
/// fetch error for any other failure.
pub async fn read_through<T, E, F, Fut, R, W>(
    fetch: F,
    read_cache: R,
    write_cache: W,
) -> Result<Read<T>, ReadError<E>>
where
    E: HasErrorCode,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, E>>,
    R: FnOnce() -> Result<Option<T>, StoreError>,
    W: FnOnce(&T) -> Result<(), StoreError>,
{
    match fetch().await {
        Ok(value) => Ok(fresh(value, write_cache)),
        Err(error) if error.error_code() == ErrorCode::Offline => from_cache(read_cache),
        Err(error) => Err(ReadError::Failed(error)),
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

fn from_cache<T, E, R>(read_cache: R) -> Result<Read<T>, ReadError<E>>
where
    R: FnOnce() -> Result<Option<T>, StoreError>,
{
    match read_cache() {
        Ok(Some(value)) => Ok(Read {
            value,
            source: Source::Cache,
            cache: CacheWrite::Done,
        }),
        Ok(None) | Err(_) => Err(ReadError::Offline),
    }
}
