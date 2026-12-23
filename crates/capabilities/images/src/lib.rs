//! The images capability crate: authenticated image loading and caching.
//!
//! [`Images::path`] answers with the file of an image, downloading it through `gatuno-http` on a
//! miss. Files live in the cover directory and are indexed in the store. A download is stored
//! only when it is an image of at most [`MAX_FILE_BYTES`]. Unpinned files share
//! [`COVER_CAP_BYTES`] and leave least recently used first.
//!
//! Callers that ask for one image at once share one download. It stops when the last of them
//! is dropped.

// The modules are public because the crate lints forbid both `pub(crate)` and an unreachable
// `pub` in a private module; they are hidden from the documentation, and only the items
// re-exported below are the API.
#[doc(hidden)]
pub mod content;
#[doc(hidden)]
pub mod flight;
#[doc(hidden)]
pub mod index;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_http::{Http, HttpError};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};

use flight::Flights;
use index::{Download, Index, Stored};

/// The most bytes one image file may have: 20 MiB. The page cache uses the same value.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// The most bytes the unpinned files of the cover store may have together: 200 MB.
pub const COVER_CAP_BYTES: u64 = 200 * 1024 * 1024;

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE image_files (\
              id INTEGER PRIMARY KEY AUTOINCREMENT, \
              key TEXT NOT NULL UNIQUE, \
              source TEXT NOT NULL, \
              bytes INTEGER NOT NULL, \
              used INTEGER NOT NULL); \
          CREATE TABLE image_pins (\
              key TEXT NOT NULL, \
              owner TEXT NOT NULL, \
              PRIMARY KEY (key, owner));",
}];

/// The image asked for. A `source` is a path of the server or a full URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageResource {
    /// The cover of a book. There is one file per book; a new source replaces it.
    Cover {
        /// The book.
        book_id: BookId,
        /// Where the cover is now.
        source: String,
    },
    /// Any other image, such as an avatar or a banner, kept by its source.
    Url {
        /// Where the image is.
        source: String,
    },
}

impl ImageResource {
    fn key(&self) -> String {
        match self {
            Self::Cover { book_id, .. } => cover_key(book_id),
            Self::Url { source } => format!("url:{source}"),
        }
    }

    fn source(&self) -> &str {
        match self {
            Self::Cover { source, .. } | Self::Url { source } => source,
        }
    }
}

fn cover_key(book_id: &BookId) -> String {
    format!("cover:{}", book_id.as_str())
}

/// Why there is no file for an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// The response declares, or reaches, more than [`MAX_FILE_BYTES`].
    #[error("image too large")]
    TooLarge,
    /// The response is not an image.
    #[error("not an image")]
    NotAnImage,
    /// The server could not be reached, or the connection broke.
    #[error("unreachable")]
    Unreachable,
    /// Every other failure. The cause is logged.
    #[error("no image")]
    Miss,
}

impl From<HttpError> for ImageError {
    fn from(error: HttpError) -> Self {
        match error {
            HttpError::TooLarge => Self::TooLarge,
            HttpError::Offline | HttpError::Transient => Self::Unreachable,
            other => missed(other),
        }
    }
}

fn missed(error: HttpError) -> ImageError {
    tracing::warn!(cause = %error, "image not fetched");
    ImageError::Miss
}

/// Why a cover could not be pinned, unpinned or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CoverError {
    /// The cover is pinned, so it is not removed.
    #[error("the cover is pinned")]
    Pinned,
    /// The index or the file could not be written. The cause is logged.
    #[error("cover storage failed")]
    Storage,
}

/// What the flights share.
#[derive(Debug)]
struct Inner {
    index: Index,
    http: Arc<Http>,
}

/// The images capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Images {
    inner: Arc<Inner>,
    flights: Arc<Flights>,
}

impl Images {
    /// The store over `directory`, indexed in `database`, which holds [`Images::set`]. Files
    /// the index does not know, left by a process that died, are removed.
    #[must_use]
    pub fn build(directory: &Path, database: Arc<Database>, http: Arc<Http>) -> Self {
        let index = Index::new(directory.to_path_buf(), database, COVER_CAP_BYTES);
        index.sweep();
        Self {
            inner: Arc::new(Inner { index, http }),
            flights: Arc::default(),
        }
    }

    /// The same store with another cap, so a test does not write [`COVER_CAP_BYTES`]. Call it
    /// before the first request.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn with_cap(mut self, cap: u64) -> Self {
        set_cap(Arc::get_mut(&mut self.inner), cap);
        self
    }

    /// The file of `resource`: the stored one, or else a download.
    ///
    /// A cover whose new source fails answers with the file of the old one.
    ///
    /// Dropping the future leaves the download to the other callers of the same image; when
    /// there is none, it stops and nothing is stored.
    ///
    /// # Errors
    /// [`ImageError`], only when no file is stored.
    pub async fn path(&self, resource: ImageResource) -> Result<PathBuf, ImageError> {
        let flight = (resource.key(), resource.source().to_owned());
        let inner = Arc::clone(&self.inner);
        self.flights.join(flight, load(inner, resource)).await
    }

    /// Keeps the cover of a book until every owner has unpinned it. The cover need not be
    /// stored yet.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn pin(&self, book_id: &BookId, owner: &str) -> Result<(), CoverError> {
        self.inner.index.pin(&cover_key(book_id), owner)
    }

    /// Releases one owner's pin.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn unpin(&self, book_id: &BookId, owner: &str) -> Result<(), CoverError> {
        self.inner.index.unpin(&cover_key(book_id), owner)
    }

    /// Removes the cover of a book and its row. There being none is success.
    ///
    /// # Errors
    /// [`CoverError::Pinned`] for a pinned cover, which is kept, and [`CoverError::Storage`].
    pub fn remove(&self, book_id: &BookId) -> Result<(), CoverError> {
        self.inner.index.remove(&cover_key(book_id))
    }
}

#[cfg(feature = "test-support")]
const fn set_cap(inner: Option<&mut Inner>, cap: u64) {
    if let Some(inner) = inner {
        inner.index.set_cap(cap);
    }
}

impl Migrations for Images {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-images", Tier::Capability, MIGRATIONS)
    }
}

/// The stored file, or the download that replaces it.
async fn load(inner: Arc<Inner>, resource: ImageResource) -> Result<PathBuf, ImageError> {
    let key = resource.key();
    let stored = inner.index.find(&key);
    if let Some(Stored { path, source }) = &stored
        && source == resource.source()
    {
        return Ok(path.clone());
    }
    let fetched = fetch(&inner, &key, resource.source()).await;
    fetched.or_else(|error| stored.map(|old| old.path).ok_or(error))
}

async fn fetch(inner: &Inner, key: &str, source: &str) -> Result<PathBuf, ImageError> {
    let response = inner
        .http
        .get(&target_of(source))
        .max_body(MAX_FILE_BYTES)
        .send()
        .await?;
    let content_type = response.headers().get("content-type");
    let content_type = content_type.and_then(|value| value.to_str().ok());
    if !content::is_image(content_type, response.body()) {
        return Err(ImageError::NotAnImage);
    }
    inner.index.keep(Download {
        key,
        source,
        body: response.body(),
    })
}

/// A source with no scheme is a path of the server, so `http` joins it to the server address.
fn target_of(source: &str) -> String {
    if source.contains("://") || source.starts_with('/') {
        return source.to_owned();
    }
    format!("/{source}")
}
