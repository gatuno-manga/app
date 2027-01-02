//! The content object: the list, the details and the read API of books.

use std::sync::Arc;

use gatuno_core::{Ask, BookId};
use gatuno_preferences::{SensitiveContent, Settings, Watch};

use super::rule;
use crate::domain::{
    Book, BookFace, BookPage, BookRepository, CacheError, ChapterRepository, ContentError,
    LabelRepository, ListQuery, Loaded, Named, Origin,
};

/// The whole answer to a request for no book.
const NOTHING_ASKED: Loaded<Vec<Book>> = Loaded {
    value: Vec::new(),
    origin: Origin::Server,
};

/// The repositories a [`Content`] reads through.
#[derive(Debug, Clone)]
pub struct Repositories {
    /// The books.
    pub books: Arc<dyn BookRepository>,
    /// The chapters and manifests.
    pub chapters: Arc<dyn ChapterRepository>,
    /// The tag list and the author list.
    pub labels: Arc<dyn LabelRepository>,
}

/// The cached books, read network first. The rule on sensitive content applies to every list;
/// a book read by its id is exempt.
#[derive(Debug, Clone)]
pub struct Content {
    pub(super) books: Arc<dyn BookRepository>,
    pub(super) chapters: Arc<dyn ChapterRepository>,
    labels: Arc<dyn LabelRepository>,
    settings: Arc<Settings>,
}

impl Content {
    /// The object over the repositories, and over the settings whose sensitive-content value the
    /// list rule follows.
    #[must_use]
    pub fn new(repositories: Repositories, settings: Arc<Settings>) -> Self {
        let Repositories {
            books,
            chapters,
            labels,
        } = repositories;
        Self {
            books,
            chapters,
            labels,
            settings,
        }
    }

    /// One page of the list (`BOOK-C1`), fetched and cached; when the server does not answer, the
    /// books this device has seen that match the query, with local totals (`BOOK-O1`). While the
    /// server is known to be away they are the answer at once; [`Content::books_asking`] can ask
    /// it all the same.
    ///
    /// With the sensitive-content value at hidden, the query asks for `Safe` books only, whatever
    /// its own filter says, on the server and in the cache alike (`BOOK-C9`). A book that comes
    /// anyway is taken out of the page, by the value when the answer arrives, and
    /// [`BookPage::hidden`] counts it. A book that came without its classes stays, unless the
    /// value went to hidden during the request. The answer is cached whole, so the book is there when the
    /// value is shown again.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and no book was ever cached; [`ContentError::Failed`]
    /// for any other failure, which is never replaced by cached data.
    pub async fn books(&self, query: &ListQuery) -> Result<Loaded<BookPage>, ContentError> {
        self.books_asking(query, Ask::Saved).await
    }

    /// [`Content::books`], going as far for an answer of the server as `ask` says.
    ///
    /// # Errors
    /// Those of [`Content::books`].
    pub async fn books_asking(
        &self,
        query: &ListQuery,
        ask: Ask,
    ) -> Result<Loaded<BookPage>, ContentError> {
        let ruled = rule::apply(query, self.settings.sensitive_content().get());
        let loaded = self.books.list(&ruled, ask).await?;
        Ok(Loaded {
            value: rule::guard(
                loaded.value,
                &ruled,
                self.settings.sensitive_content().get(),
            ),
            origin: loaded.origin,
        })
    }

    /// The books this device has seen that match the query, under the sensitive-content rule,
    /// with no call to the server: for a page that shows them although the server answered with
    /// an error.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn saved_books(&self, query: &ListQuery) -> Result<Vec<Book>, CacheError> {
        let value = self.settings.sensitive_content().get();
        let ruled = rule::apply(query, value);
        let found = self.books.saved(&ruled)?;
        Ok(found.map_or_else(Vec::new, |page| rule::guard(page, &ruled, value).books))
    }

    /// The books of `ids` in that order, asked for in one request and cached (#948); when the server
    /// does not answer, the ones this device has seen. Exempt from the sensitive-content rule, as
    /// every read by id. With no id nothing is asked.
    ///
    /// The ids become one address, so this is for a handful of books, not for a library.
    ///
    /// A book that is not in the answer is one of two things, and [`Loaded::origin`] tells which:
    /// from [`Origin::Server`] the server does not have it or does not let the user see it; from
    /// [`Origin::Cache`] it is not saved here and could not be asked for. The server's answer can
    /// be 3 minutes old.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and none of them was ever cached;
    /// [`ContentError::Failed`] for any other failure, which is never replaced by cached data.
    pub async fn books_by_ids(
        &self,
        ids: &[BookId],
        ask: Ask,
    ) -> Result<Loaded<Vec<Book>>, ContentError> {
        match ids {
            // The server takes no ids for no filter at all, and answers every book.
            [] => Ok(NOTHING_ASKED),
            _ => self.books.by_ids(ids, ask).await,
        }
    }

    /// The sensitive-content value the list rule follows: the current one, and the next when it
    /// changes. A caller that holds a list reloads it on a change.
    #[must_use]
    pub fn sensitive_content(&self) -> Watch<SensitiveContent> {
        self.settings.sensitive_content().subscribe()
    }

    /// The details of a book (exempt from the sensitive-content rule), fetched and cached;
    /// offline, the copy of a book this device opened.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the book was never cached (`BOOK-O7`);
    /// [`ContentError::Failed`] for any other failure.
    pub async fn book_details(&self, book: &BookId) -> Result<Loaded<Book>, ContentError> {
        self.book_details_asking(book, Ask::Saved).await
    }

    /// [`Content::book_details`], going as far for an answer of the server as `ask` says.
    ///
    /// # Errors
    /// Those of [`Content::book_details`].
    pub async fn book_details_asking(
        &self,
        book: &BookId,
        ask: Ask,
    ) -> Result<Loaded<Book>, ContentError> {
        self.books.details(book, ask).await
    }

    /// The public read API (exempt from the sensitive-content rule, so continue reading can use
    /// it): a book by id from the cache, with no network call. `None` when this
    /// device never saw the book.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn book(&self, book: &BookId) -> Result<Option<Book>, CacheError> {
        self.books.cached(book)
    }

    /// What a list shows of each of `books` this device has for the user of the session, in no order
    /// and with no network call: one query, for a caller with hundreds of them (#986). A book that
    /// is not in the cache is not in the answer.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn faces(&self, books: &[BookId]) -> Result<Vec<BookFace>, CacheError> {
        self.books.faces(books)
    }

    /// The tag list, the options of the tag filters, fetched and stored (`BOOK-G4`); with the
    /// server unreachable, the list stored by the last fetch, and [`Origin::Cache`] says so.
    ///
    /// [`Origin::Cache`]: crate::domain::Origin::Cache
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the list was never loaded;
    /// [`ContentError::Failed`] for any other failure.
    pub async fn tags(&self) -> Result<Loaded<Vec<Named>>, ContentError> {
        self.labels.tags().await
    }

    /// The author list, the options of the author filter, fetched and stored (`BOOK-G4`); with
    /// the server unreachable, the list stored by the last fetch.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the list was never loaded;
    /// [`ContentError::Failed`] for any other failure.
    pub async fn authors(&self) -> Result<Loaded<Vec<Named>>, ContentError> {
        self.labels.authors().await
    }

    /// Deletes the stored tag and author lists of everyone but the user of the session, for the sign-out sequence of the app crate and a
    /// change of user: the server filters them by the sensitive-content weight of the user, so
    /// another user, or a guest offline, must not be served them. Cached books and chapters stay
    /// (see `BOOK-O6`).
    ///
    /// # Errors
    /// [`CacheError`] when a stored list may remain.
    pub fn clear_lists(&self) -> Result<(), CacheError> {
        self.labels.clear()
    }
}
