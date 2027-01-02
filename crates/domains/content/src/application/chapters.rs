//! The chapters of the content object: the list, the manifest and their read API.

use std::time::Duration;

use gatuno_core::{Ask, BookId, ChapterId, RequestScope};

use super::Content;
use crate::domain::{
    CacheError, Chapter, ChapterPage, ChapterQuery, ContentError, Loaded, Manifest, ManifestFailure,
};

impl Content {
    /// One page of a book's chapter list (`BOOK-C14`), fetched and cached; offline, the cached
    /// list of the book (`BOOK-O7`).
    ///
    /// Chapters are cached only for a book that is cached: fetch its details (or list it) first,
    /// or the answer is returned but nothing is stored. An offline answer (`Origin::Cache`) is
    /// what this device saw, which can be a part of the list (one page, one language): its
    /// `next_cursor` being `None` does not say the book has no more chapters, and the list is
    /// never to be shown as complete.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the list of the book was never opened, never an
    /// empty page; [`ContentError::Failed`] for any other failure.
    pub async fn chapters(
        &self,
        query: &ChapterQuery,
    ) -> Result<Loaded<ChapterPage>, ContentError> {
        self.chapters_asking(query, Ask::Saved).await
    }

    /// [`Content::chapters`], going as far for an answer of the server as `ask` says.
    ///
    /// # Errors
    /// Those of [`Content::chapters`].
    pub async fn chapters_asking(
        &self,
        query: &ChapterQuery,
        ask: Ask,
    ) -> Result<Loaded<ChapterPage>, ContentError> {
        self.chapters.list(query, ask).await
    }

    /// The manifest of a chapter, fetched and cached; offline, the stored one. As for
    /// [`Content::chapters`], nothing is stored when the chapter's book is not cached.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and no manifest of the chapter is stored;
    /// [`ContentError::Failed`] for any other failure.
    pub async fn chapter_manifest(
        &self,
        chapter: &ChapterId,
    ) -> Result<Loaded<Manifest>, ContentError> {
        self.chapter_manifest_asking(chapter, Ask::Saved).await
    }

    /// [`Content::chapter_manifest`], going as far for an answer of the server as `ask` says.
    ///
    /// # Errors
    /// Those of [`Content::chapter_manifest`].
    pub async fn chapter_manifest_asking(
        &self,
        chapter: &ChapterId,
        ask: Ask,
    ) -> Result<Loaded<Manifest>, ContentError> {
        self.chapters.manifest(chapter, ask).await
    }

    /// One attempt to fetch the manifest of a chapter from the server, for a download: it never
    /// answers from the cache, never retries, and waits `receive` for the answer. A manifest it
    /// gets is cached as [`Content::chapter_manifest`] caches one, so the reader finds it
    /// offline. What to retry is the caller's.
    ///
    /// # Errors
    /// [`ManifestFailure`] says why there is no manifest.
    pub async fn fetch_chapter_manifest(
        &self,
        chapter: &ChapterId,
        receive: Duration,
    ) -> Result<Manifest, ManifestFailure> {
        self.chapters.fetch_manifest(chapter, receive).await
    }

    /// The chapters of `ids`, asked of the server in one request and cached where their book is
    /// (#132): for a list that shows chapters this device never opened. What the server does not
    /// have, or does not let the reader see, is not in the answer. With no id nothing is asked.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when the server does not answer; [`ContentError::Failed`] for any
    /// other failure.
    pub async fn chapters_by_ids(&self, ids: &[ChapterId]) -> Result<Vec<Chapter>, ContentError> {
        match ids {
            [] => Ok(Vec::new()),
            _ => self.chapters.fetch_many(ids).await,
        }
    }

    /// The public read API: a chapter by id from the cache, with no network call. Its
    /// `neighbours` are the previous and next chapter once a response of the chapter itself gave
    /// them. `None` when this device never saw the chapter, which includes a chapter of a book
    /// that was not cached when it was fetched (it was not stored).
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn chapter(&self, chapter: &ChapterId) -> Result<Option<Chapter>, CacheError> {
        self.chapters.cached(chapter)
    }

    /// The public read API: the cached chapters of a book, ascending by index, with no network
    /// call. A part of the list when only some pages or languages were fetched.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn book_chapters(&self, book: &BookId) -> Result<Vec<Chapter>, CacheError> {
        self.chapters.cached_of_book(book)
    }

    /// The public read API: the stored manifest of a chapter, with no network call. `None` when
    /// none was fetched, or when its book was not cached when it was (a manifest of a book that
    /// is not cached is not stored: fetch the book first, and treat `None` as "not stored").
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn stored_manifest(&self, chapter: &ChapterId) -> Result<Option<Manifest>, CacheError> {
        self.chapters.cached_manifest(chapter)
    }

    /// The language the user of the session chose to see of `book` (#1044); none is every
    /// language. It is kept on this device per user.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn chosen_language(&self, book: &BookId) -> Result<Option<String>, CacheError> {
        self.chapters.language(book)
    }

    /// Keeps that choice for the user of `scope`; none is every language.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn choose_language(
        &self,
        scope: &RequestScope,
        choice: (&BookId, Option<&str>),
    ) -> Result<(), CacheError> {
        self.chapters.keep_language(scope, choice)
    }
}
