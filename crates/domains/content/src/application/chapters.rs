//! The chapters of the content object: the list, the manifest and their read API.

use gatuno_core::{BookId, ChapterId};

use super::Content;
use crate::domain::{
    CacheError, Chapter, ChapterPage, ChapterQuery, ContentError, Loaded, Manifest,
};

impl Content {
    /// One page of a book's chapter list (`BOOK-C14`), fetched and cached; offline, the cached
    /// list of the book (`BOOK-O7`).
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the list of the book was never opened, never an
    /// empty page; [`ContentError::Failed`] for any other failure.
    pub async fn chapters(
        &self,
        query: &ChapterQuery,
    ) -> Result<Loaded<ChapterPage>, ContentError> {
        self.chapters.list(query).await
    }

    /// The manifest of a chapter, fetched and cached; offline, the stored one.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and no manifest of the chapter is stored;
    /// [`ContentError::Failed`] for any other failure.
    pub async fn chapter_manifest(
        &self,
        chapter: &ChapterId,
    ) -> Result<Loaded<Manifest>, ContentError> {
        self.chapters.manifest(chapter).await
    }

    /// The public read API: a chapter by id from the cache, with no network call. Its
    /// `neighbours` are the previous and next chapter once a response of the chapter itself gave
    /// them. `None` when this device never saw the chapter.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn chapter(&self, chapter: &ChapterId) -> Result<Option<Chapter>, CacheError> {
        self.chapters.cached(chapter)
    }

    /// The public read API: the cached chapters of a book, ascending by index, with no network
    /// call.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn book_chapters(&self, book: &BookId) -> Result<Vec<Chapter>, CacheError> {
        self.chapters.cached_of_book(book)
    }

    /// The public read API: the stored manifest of a chapter, with no network call. `None` when
    /// none was fetched.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn stored_manifest(&self, chapter: &ChapterId) -> Result<Option<Manifest>, CacheError> {
        self.chapters.cached_manifest(chapter)
    }
}
