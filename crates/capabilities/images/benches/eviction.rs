//! Benchmarks of the eviction of the cover store and of the page cache, through the public
//! API (#648).
//!
//! The store is full: `files` unpinned images that together are exactly its bound. Downloads
//! come from the scripted transport, so no socket is in the time; the files are real, in the
//! temporary directory, and the index is the in-memory store. Run them with
//! `just rust-bench`; `just rust-bench-check` runs each once, as a test.

use std::cell::Cell;
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use bytes::Bytes;
use divan::Bencher;
use gatuno_core::{BookId, ServerOrigin};
use gatuno_http::{Config, Credentials, Http, Reachability, ReplyFuture, WireResponse};
use gatuno_images::{CoverError, Directories, ImageError, ImageResource, Images, PageResource};
use gatuno_store::Migrations;
use gatuno_testkit::bench::{counted, verdict};
use gatuno_testkit::{TestkitError, in_memory_store, runtime, signed_in_session};
use http::header::CONTENT_TYPE;
use http::{HeaderMap, HeaderValue, StatusCode};
use tempfile::TempDir;
use tokio::runtime::Runtime;

/// The size of every image: a cover thumbnail is some tens of KiB.
const IMAGE_BYTES: usize = 32 * 1024;
/// The body of every answer. Its content type says it is an image, so its bytes are not read.
static IMAGE: [u8; IMAGE_BYTES] = [0; IMAGE_BYTES];
const BOOK: &str = "123e4567-e89b-12d3-a456-426614174000";

fn main() -> Result<(), TestkitError> {
    divan::main();
    verdict()
}

fn image() -> ReplyFuture {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("image/png"));
    let body = Bytes::from_static(&IMAGE);
    Box::pin(async move {
        Ok(WireResponse {
            status: StatusCode::OK,
            headers,
            body,
        })
    })
}

/// A cover store and a page cache that each hold at most `files` images, and the number of the
/// next image to ask for.
struct Rig {
    images: Images,
    next: Cell<usize>,
    runtime: Runtime,
    _directory: TempDir,
}

impl Rig {
    /// A rig whose cover store holds `files` images, so the next download evicts one.
    fn full_of_covers(files: usize) -> Result<Self, Box<dyn Error>> {
        let rig = Self::empty(files)?;
        (0..files).try_for_each(|_| rig.cover().map(drop))?;
        Ok(rig)
    }

    /// A rig whose page cache holds `files` pages, so the next download evicts one.
    fn full_of_pages(files: usize) -> Result<Self, Box<dyn Error>> {
        let rig = Self::empty(files)?;
        (0..files).try_for_each(|_| rig.page().map(drop))?;
        Ok(rig)
    }

    fn empty(files: usize) -> Result<Self, Box<dyn Error>> {
        let runtime = runtime()?;
        let directory = TempDir::new()?;
        let directories = Directories {
            covers: directory.path().join("covers"),
            pages: directory.path().join("pages"),
        };
        let database = Arc::new(in_memory_store(&[Images::set()])?);
        let bound = u64::try_from(files.saturating_mul(IMAGE_BYTES))?;
        // More free space than any bound, so the ceiling is the bound of the page cache.
        let free = Arc::new(AtomicU64::new(u64::MAX));
        let images = Images::build(directories, database, scripted(&runtime)?)
            .with_cap(bound)
            .with_page_bound(bound, free);
        Ok(Self {
            images,
            next: Cell::new(0),
            runtime,
            _directory: directory,
        })
    }

    const fn number(&self) -> usize {
        self.next.replace(self.next.get().wrapping_add(1))
    }

    /// Asks for an image the cover store does not hold.
    fn cover(&self) -> Result<PathBuf, ImageError> {
        let source = format!("/images/{}.png", self.number());
        self.runtime
            .block_on(self.images.path(ImageResource::Url { source }))
    }

    /// Asks for a page the page cache does not hold.
    fn page(&self) -> Result<PathBuf, ImageError> {
        self.page_numbered(self.number())
    }

    fn page_numbered(&self, number: usize) -> Result<PathBuf, ImageError> {
        let page = PageResource {
            resource_id: format!("page-{number}"),
            source: format!("/pages/{number}.png"),
            credentials: Credentials::Session,
        };
        self.runtime.block_on(self.images.page(page))
    }

    /// Releases a pin nobody holds: the cover store runs its eviction and finds nothing to
    /// remove.
    fn unpin(&self) -> Result<(), Box<dyn Error>> {
        let book = BookId::new(BOOK)?;
        Ok::<_, CoverError>(self.images.unpin(&book, "bench")?).map_err(Into::into)
    }
}

/// A client on the scripted transport, which answers every request with [`image`].
fn scripted(runtime: &Runtime) -> Result<Arc<Http>, Box<dyn Error>> {
    let origin = ServerOrigin::new("https://gatuno.example")?;
    let config = Config::new(signed_in_session(&origin)?, Some(origin.into()), "device-1");
    // The client spawns its probe on the runtime it is built in.
    let _context = runtime.enter();
    let http = Http::with_reachability(config, Reachability::Reachable, |_| image());
    Ok(Arc::new(http))
}

/// One download into a full cover store: the file and its row are written, and the least
/// recently used file is evicted. The scripted transport records every request, so the number
/// of iterations is fixed: 50 samples of 10 downloads.
#[divan::bench(args = [100, 1000], sample_count = 50, sample_size = 10)]
fn cover_download_into_a_full_store(bencher: Bencher<'_, '_>, files: usize) {
    let Some(rig) = counted(Rig::full_of_covers(files)) else {
        return;
    };
    bencher.bench_local(|| counted(rig.cover()));
}

/// The eviction alone, on a cover store that is at its cap: the running total is read, it is
/// within the bound, and no file is removed.
#[divan::bench(args = [100, 1000])]
fn cover_eviction_pass_at_the_cap(bencher: Bencher<'_, '_>, files: usize) {
    let Some(rig) = counted(Rig::full_of_covers(files)) else {
        return;
    };
    bencher.bench_local(|| counted(rig.unpin()));
}

/// One download into a full page cache, as when a reader turns to a page it has not shown:
/// the bound is read, the file and its row are written, and the oldest page is evicted.
#[divan::bench(args = [100, 1000], sample_count = 50, sample_size = 10)]
fn page_download_into_a_full_cache(bencher: Bencher<'_, '_>, files: usize) {
    let Some(rig) = counted(Rig::full_of_pages(files)) else {
        return;
    };
    bencher.bench_local(|| counted(rig.page()));
}

/// A page the cache holds, as when a reader turns back: the key is hashed, the row is found
/// and marked as used, and nothing is downloaded.
#[divan::bench(args = [100, 1000])]
fn page_hit(bencher: Bencher<'_, '_>, files: usize) {
    let Some(rig) = counted(Rig::full_of_pages(files)) else {
        return;
    };
    // The newest page: it was not evicted while the cache filled.
    let newest = files.saturating_sub(1);
    bencher.bench_local(|| counted(rig.page_numbered(newest)));
}
