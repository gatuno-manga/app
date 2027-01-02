//! The chapters of many books in one GraphQL request (`DOWN-C16`).

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_http::{Http, HttpError};
use serde::{Deserialize, Serialize};

use crate::domain::{Listed, Listing, ListingError, Listings, PortFuture, Readiness};

/// The server rejects a page smaller than this.
const MIN_LIMIT: usize = 5;

/// Only ids and scraping states are asked for. `Book.chapters` without a filter loads the chapters
/// of every listed book in one query on the server, in every language, with no paging.
const QUERY: &str = "query NewChapters($filter: BookFilterInput) { books(filter: $filter) { \
                     data { id chapters { data { id scrapingStatus languageCode } } } } }";

#[derive(Debug, Serialize)]
struct Variables<'ids> {
    filter: Filter<'ids>,
}

#[derive(Debug, Serialize)]
struct Filter<'ids> {
    ids: Vec<&'ids str>,
    limit: usize,
}

#[derive(Debug, Deserialize)]
struct Answer {
    books: Option<Page<BookRow>>,
}

#[derive(Debug, Deserialize)]
struct Page<T> {
    data: Vec<Option<T>>,
}

#[derive(Debug, Deserialize)]
struct BookRow {
    #[serde(rename = "id")]
    ident: String,
    chapters: Option<Page<ChapterRow>>,
}

#[derive(Debug, Deserialize)]
struct ChapterRow {
    #[serde(rename = "id")]
    ident: String,
    #[serde(rename = "scrapingStatus")]
    status: Option<String>,
    #[serde(rename = "languageCode")]
    language: Option<String>,
}

/// The listing over the client.
#[derive(Debug, Clone)]
pub struct HttpListing {
    http: Arc<Http>,
}

impl HttpListing {
    /// The listing over the one client of the app.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }

    /// One book's chapters can be resolved while another's fail, so the data beside errors is
    /// used (#570): a book whose chapters, or one of them, are `null` is left out of the answer, like one the
    /// server did not return.
    async fn read(&self, books: &[BookId]) -> Result<Listings, ListingError> {
        let variables = Variables {
            filter: Filter {
                ids: books.iter().map(BookId::as_str).collect(),
                limit: books.len().max(MIN_LIMIT),
            },
        };
        let answer = self
            .http
            .graphql_partial::<_, Answer>(QUERY, &variables)
            .await
            .map_err(failed)?;
        let rows = answer
            .data
            .books
            .ok_or(ListingError::Failed(HttpError::Graphql.code()))?;
        Ok(rows.data.into_iter().flatten().filter_map(listed).collect())
    }
}

const fn failed(error: HttpError) -> ListingError {
    match error {
        HttpError::Offline => ListingError::Offline,
        other => ListingError::Failed(other.code()),
    }
}

/// Same rule as the reader: no status means nothing to scrape.
const fn readiness_of(status: Option<&str>) -> Readiness {
    match status {
        None => Readiness::Ready,
        Some(text) if text.eq_ignore_ascii_case("ready") => Readiness::Ready,
        Some(_) => Readiness::Pending,
    }
}

fn listed(row: BookRow) -> Option<(BookId, Vec<Listed>)> {
    let book = BookId::new(&row.ident).ok()?;
    // A `null` element is a chapter that failed to resolve (a partial answer): the list is not
    // whole, so the book is left out and no baseline is taken from it (#772).
    let chapters = row.chapters?.data.into_iter().collect::<Option<Vec<_>>>()?;
    let found = chapters
        .into_iter()
        .filter_map(|each| {
            let readiness = readiness_of(each.status.as_deref());
            ChapterId::new(&each.ident).ok().map(|chapter| Listed {
                chapter,
                readiness,
                language: each.language,
            })
        })
        .collect();
    Some((book, found))
}

impl Listing for HttpListing {
    fn list<'port>(
        &'port self,
        books: &'port [BookId],
    ) -> PortFuture<'port, Result<Listings, ListingError>> {
        Box::pin(self.read(books))
    }
}
