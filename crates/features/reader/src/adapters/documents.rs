//! The document cache: a document file of a chapter read online, in a Rust-owned directory.
//!
//! A document is one file the size of a book, so it does not go through the page cache of
//! `images`, which refuses what is not an image and stops at 20 MiB. The file is fetched with
//! the one HTTP client, streamed to a part file, checked against the first bytes of its format,
//! and renamed to `<key>.<format>`, where the key is the SHA-256 of the server origin and the
//! source. Nothing of a refused, aborted or failed download stays. At most [`KEPT_FILES`] files
//! stay, the least recently used leaving first. Like the page cache, it is read only while the
//! server answers (decision 53).

use std::fmt::Write as _;
use std::fs::{File, create_dir_all, read_dir, remove_file, rename};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

use gatuno_content::DocumentFormat;
use gatuno_core::ServerOrigin;
use gatuno_http::{Download, Http, HttpError, Reachability};
use sha2::{Digest, Sha256};

use crate::domain::{
    DocumentFailure, DocumentFiles, DocumentRequest, MAX_DOCUMENT_BYTES, PortFuture,
};

/// How many document files stay on disk: with [`MAX_DOCUMENT_BYTES`] each, the directory is
/// bounded at 512 MiB.
pub const KEPT_FILES: usize = 4;

/// The documents of the server, in a directory of their own.
#[derive(Debug, Clone)]
pub struct DiskDocuments {
    http: Arc<Http>,
    directory: PathBuf,
    parts: Arc<AtomicU64>,
}

impl DiskDocuments {
    /// The cache over `http`, in `directory` (made on the first download).
    #[must_use]
    pub fn new(http: Arc<Http>, directory: PathBuf) -> Self {
        Self {
            http,
            directory,
            parts: Arc::default(),
        }
    }

    /// The file a request is kept in.
    fn file_of(&self, request: &DocumentRequest) -> Result<PathBuf, DocumentFailure> {
        let address = self.http.base_url().ok_or(DocumentFailure::Miss)?;
        let key = key_of(address.origin(), &request.source);
        Ok(self
            .directory
            .join(format!("{key}.{}", request.format.name())))
    }

    async fn document(&self, request: &DocumentRequest) -> Result<PathBuf, DocumentFailure> {
        self.answering()?;
        let file = self.file_of(request)?;
        match cached(&file) {
            Some(hit) => Ok(hit),
            None => self.fresh(request, file).await,
        }
    }

    /// The cache is read only while the server answers.
    fn answering(&self) -> Result<(), DocumentFailure> {
        match self.http.reachability().current() {
            Reachability::Reachable => Ok(()),
            Reachability::Unreachable => Err(DocumentFailure::Unreachable),
        }
    }

    async fn fresh(
        &self,
        request: &DocumentRequest,
        file: PathBuf,
    ) -> Result<PathBuf, DocumentFailure> {
        request
            .declared
            .is_none_or(|size| size <= MAX_DOCUMENT_BYTES)
            .then_some(())
            .ok_or(DocumentFailure::TooLarge)?;
        self.download(request, &file).await?;
        Ok(file)
    }

    async fn download(
        &self,
        request: &DocumentRequest,
        file: &Path,
    ) -> Result<(), DocumentFailure> {
        let url = target_of(&request.source);
        let mut stream = self.http.get(&url).send_stream().await.map_err(refused)?;
        declared_within_limit(&stream)?;
        let part = self.part_of(file);
        let written = write_part(&mut stream, &part).await;
        let checked = written.and_then(|()| has_format(&part, request.format));
        finish(checked, &part, file)
    }

    fn part_of(&self, file: &Path) -> PathBuf {
        let number = self.parts.fetch_add(1, Ordering::Relaxed);
        let name = file.file_name().map(|each| each.to_string_lossy());
        let name = name.as_deref().unwrap_or("document");
        self.directory.join(format!("{name}.{number}.part"))
    }
}

impl DocumentFiles for DiskDocuments {
    fn fetch<'port>(
        &'port self,
        request: &'port DocumentRequest,
    ) -> PortFuture<'port, Result<PathBuf, DocumentFailure>> {
        Box::pin(self.document(request))
    }

    fn missing(&self, request: &DocumentRequest) {
        discard_found(self.file_of(request).ok());
    }
}

/// Moves a checked part file into place and drops the files over the limit; a failure removes
/// the part file.
fn finish(
    checked: Result<(), DocumentFailure>,
    part: &Path,
    file: &Path,
) -> Result<(), DocumentFailure> {
    match checked {
        Ok(()) => keep(part, file),
        Err(failure) => {
            discard(part);
            Err(failure)
        }
    }
}

fn keep(part: &Path, file: &Path) -> Result<(), DocumentFailure> {
    rename(part, file).map_err(|error| io_failed(&error))?;
    evict(file);
    Ok(())
}

/// The `Content-Length` the server declares is checked before the first byte is read.
fn declared_within_limit(stream: &Download) -> Result<(), DocumentFailure> {
    let length = stream.headers().get("content-length");
    let length = length.and_then(|value| value.to_str().ok());
    let length = length.and_then(|text| text.trim().parse::<u64>().ok());
    length
        .is_none_or(|size| size <= MAX_DOCUMENT_BYTES)
        .then_some(())
        .ok_or(DocumentFailure::TooLarge)
}

/// Streams the body into `part`, stopping at the limit.
async fn write_part(stream: &mut Download, part: &Path) -> Result<(), DocumentFailure> {
    if let Some(directory) = part.parent() {
        create_dir_all(directory).map_err(|error| io_failed(&error))?;
    }
    let mut out = File::create(part).map_err(|error| io_failed(&error))?;
    let mut total: u64 = 0;
    while let Some(chunk) = stream.chunk().await.map_err(refused)? {
        total = total.saturating_add(u64::try_from(chunk.len()).unwrap_or(u64::MAX));
        (total <= MAX_DOCUMENT_BYTES)
            .then_some(())
            .ok_or(DocumentFailure::TooLarge)?;
        out.write_all(&chunk).map_err(|error| io_failed(&error))?;
    }
    out.flush().map_err(|error| io_failed(&error))
}

/// Whether the first bytes of `part` are those of `format`: `%PDF-` for a PDF, a ZIP local
/// header for an EPUB. A login page the server answers with 200 is not a document.
fn has_format(part: &Path, format: DocumentFormat) -> Result<(), DocumentFailure> {
    let mut head = [0_u8; 5];
    let mut file = File::open(part).map_err(|error| io_failed(&error))?;
    let read = file.read(&mut head).map_err(|error| io_failed(&error))?;
    let head = head.get(..read).unwrap_or_default();
    let magic: &[u8] = match format {
        DocumentFormat::Pdf => b"%PDF-",
        DocumentFormat::Epub => b"PK\x03\x04",
    };
    head.starts_with(magic)
        .then_some(())
        .ok_or(DocumentFailure::NotADocument)
}

/// Drops every file but the [`KEPT_FILES`] most recently used, never `keep`.
fn evict(keep: &Path) {
    let Some(directory) = keep.parent() else {
        return;
    };
    let mut files: Vec<(SystemTime, PathBuf)> = read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| Some((entry.metadata().ok()?.modified().ok()?, entry.path())))
        .filter(|(_, path)| path.extension().is_some_and(|each| each != "part"))
        .collect();
    files.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let stale = files.into_iter().filter(|(_, path)| path != keep);
    stale
        .skip(KEPT_FILES - 1)
        .for_each(|(_, path)| discard(&path));
}

fn touch(file: &Path) {
    let opened = File::options().write(true).open(file);
    opened
        .and_then(|each| each.set_modified(SystemTime::now()))
        .unwrap_or_default();
}

/// The file of a hit, whose use is noted.
fn cached(file: &Path) -> Option<PathBuf> {
    is_file(file).then(|| {
        touch(file);
        file.to_path_buf()
    })
}

fn discard_found(file: Option<PathBuf>) {
    if let Some(found) = file {
        discard(&found);
    }
}

fn discard(file: &Path) {
    match remove_file(file) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => unremoved(&error),
        _ => (),
    }
}

fn unremoved(error: &std::io::Error) {
    tracing::warn!(%error, "a document file was not removed");
}

fn is_file(file: &Path) -> bool {
    file.metadata()
        .is_ok_and(|found| found.is_file() && found.len() > 0)
}

fn key_of(origin: &ServerOrigin, source: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(origin.as_str());
    hasher.update([0]);
    hasher.update(source);
    hasher
        .finalize()
        .iter()
        .copied()
        .fold(String::new(), with_byte)
}

/// Writing to a `String` does not fail.
fn with_byte(mut text: String, byte: u8) -> String {
    write!(text, "{byte:02x}").unwrap_or_default();
    text
}

/// A source with no scheme is a path of the server, so `http` joins it to the server address.
fn target_of(source: &str) -> String {
    if source.contains("://") || source.starts_with('/') {
        return source.to_owned();
    }
    format!("/{source}")
}

fn io_failed(error: &std::io::Error) -> DocumentFailure {
    tracing::warn!(%error, "the document file could not be written");
    DocumentFailure::Miss
}

fn refused(error: HttpError) -> DocumentFailure {
    match error {
        HttpError::TooLarge => DocumentFailure::TooLarge,
        HttpError::Offline | HttpError::Transient => DocumentFailure::Unreachable,
        HttpError::Status { code, .. } => DocumentFailure::Code(code),
        other => missed(other),
    }
}

fn missed(error: HttpError) -> DocumentFailure {
    tracing::warn!(cause = %error, "document not fetched");
    DocumentFailure::Miss
}
