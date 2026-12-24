//! The file of a document chapter (PDF or EPUB), had the way a page is: the download first,
//! else the server through the document cache (#753).
//!
//! Downloaded, the chapter has one file, `document.<format>`; a file that is gone opens the
//! download again, which pauses a broken record and sends the session online. Online, the
//! document cache fetches the file into a Rust-owned directory; a file gone when it is answered
//! is fetched once more and then fails (decision 47), and a typed failure is never asked again.

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_content::DocumentFormat;

use super::{Plan, Session, locked};
use crate::domain::{Body, DocumentError, DocumentFailure, DocumentRequest};

impl Session {
    /// The file of the document of the chapter. The path is for the document renderer of
    /// Rust's image pipeline and never one Kotlin opens over HTTP.
    ///
    /// # Errors
    ///
    /// [`DocumentError`] says why there is none.
    pub async fn document(&self) -> Result<PathBuf, DocumentError> {
        let (format, size) = self.described()?;
        let plan = self.plan();
        match &*plan {
            Plan::Downloaded(files) => self.downloaded_document(files, (format, size)).await,
            Plan::Online(urls) => self.online_document(urls, (format, size)).await,
        }
    }

    /// The caller found the file of the document gone when it opened it: the next request
    /// fetches it again, once (decision 47).
    pub async fn report_document_missing(&self) {
        let served = locked(&self.document).take();
        match served {
            Some(request) => self.ports.documents.missing(&request),
            None => self.drop_download().await,
        }
    }

    const fn described(&self) -> Result<(DocumentFormat, Option<u64>), DocumentError> {
        match &self.loaded.body {
            Body::Document { format, size_bytes } => Ok((*format, *size_bytes)),
            Body::Pages | Body::Text(_) => Err(DocumentError::NotADocument),
        }
    }

    async fn downloaded_document(
        &self,
        files: &[PathBuf],
        described: (DocumentFormat, Option<u64>),
    ) -> Result<PathBuf, DocumentError> {
        let file = files.first().filter(|each| self.ports.pages.present(each));
        match file {
            Some(found) => Ok(found.clone()),
            None => self.lost_document(described).await,
        }
    }

    /// The file of the download is gone: the download is opened again, and the document is read
    /// from what is left, online when the record is broken.
    async fn lost_document(
        &self,
        described: (DocumentFormat, Option<u64>),
    ) -> Result<PathBuf, DocumentError> {
        self.reopen().await;
        let plan = self.plan();
        match &*plan {
            Plan::Downloaded(files) => files
                .first()
                .filter(|each| self.ports.pages.present(each))
                .cloned()
                .ok_or(DocumentError::Miss),
            Plan::Online(urls) => self.online_document(urls, described).await,
        }
    }

    async fn online_document(
        &self,
        urls: &[String],
        (format, size): (DocumentFormat, Option<u64>),
    ) -> Result<PathBuf, DocumentError> {
        let source = urls.first().ok_or(DocumentError::Miss)?;
        let request = DocumentRequest {
            source: source.clone(),
            format,
            declared: size,
        };
        let file = self.fetched_document(&request).await?;
        *locked(&self.document) = Some(request);
        Ok(file)
    }

    /// A file that is gone when it is answered is a miss, fetched again once; a second one
    /// fails.
    async fn fetched_document(&self, request: &DocumentRequest) -> Result<PathBuf, DocumentError> {
        let documents = Arc::clone(&self.ports.documents);
        let first = documents.fetch(request).await.map_err(refused)?;
        match self.ports.pages.present(&first).then_some(first) {
            Some(file) => Ok(file),
            None => self.refetched_document(request).await,
        }
    }

    async fn refetched_document(
        &self,
        request: &DocumentRequest,
    ) -> Result<PathBuf, DocumentError> {
        let documents = Arc::clone(&self.ports.documents);
        documents.missing(request);
        let second = documents.fetch(request).await.map_err(refused)?;
        self.ports
            .pages
            .present(&second)
            .then_some(second)
            .ok_or(DocumentError::Miss)
    }
}

const fn refused(failure: DocumentFailure) -> DocumentError {
    match failure {
        DocumentFailure::TooLarge => DocumentError::TooLarge,
        DocumentFailure::NotADocument => DocumentError::NotTheFormat,
        DocumentFailure::Unreachable => DocumentError::Offline,
        DocumentFailure::Timeout => DocumentError::Timeout,
        DocumentFailure::Code(code) => DocumentError::Code(code),
        DocumentFailure::Miss => DocumentError::Miss,
    }
}
