//! The books of the home over `content`.

use std::sync::Arc;

use gatuno_content::{
    Book, Content, ContentError, ListQuery, Loaded, Order, OrderBy, Origin, SensitiveContent, Watch,
};
use gatuno_core::{Ask, BookId};

use crate::domain::{
    HomeBook, Library, PortFuture, SECTION_BOOKS, Sort, SortDirection, SortField, Watcher, Watching,
};

/// The port over [`Content`].
#[derive(Debug, Clone)]
pub struct ContentLibrary {
    content: Arc<Content>,
}

impl ContentLibrary {
    /// The port over `content`.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }

    async fn page(&self, sort: Sort, ask: Ask) -> Result<Loaded<Vec<HomeBook>>, ContentError> {
        let query = query_of(sort);
        let loaded = self.content.books_asking(&query, ask).await?;
        Ok(cards(&loaded.value.books, loaded.origin))
    }

    /// Reads the store off the async threads. A store that cannot be read counts as nothing saved.
    async fn stored(&self, sort: Sort) -> Vec<HomeBook> {
        let (content, query) = (Arc::clone(&self.content), query_of(sort));
        let read = tokio::task::spawn_blocking(move || listed(&content, &query));
        read.await.unwrap_or_default()
    }

    async fn asked(&self, ids: &[BookId], ask: Ask) -> Result<Loaded<Vec<HomeBook>>, ContentError> {
        let loaded = self.content.books_by_ids(ids, ask).await?;
        Ok(cards(&loaded.value, loaded.origin))
    }
}

fn listed(content: &Content, query: &ListQuery) -> Vec<HomeBook> {
    let found = content.saved_books(query).unwrap_or_default();
    found.iter().map(HomeBook::from).collect()
}

fn query_of(sort: Sort) -> ListQuery {
    ListQuery {
        limit: SECTION_BOOKS,
        order_by: field_of(sort.field),
        order: direction_of(sort.direction),
        ..ListQuery::default()
    }
}

fn cards(books: &[Book], origin: Origin) -> Loaded<Vec<HomeBook>> {
    Loaded {
        value: books.iter().map(HomeBook::from).collect(),
        origin,
    }
}

/// Reads the store off the async threads. A book that cannot be read counts as not saved.
async fn saved(content: Arc<Content>, ids: Vec<BookId>) -> Vec<HomeBook> {
    let read = tokio::task::spawn_blocking(move || {
        let found = ids
            .iter()
            .filter_map(|each| content.book(each).ok().flatten());
        found.map(|book| HomeBook::from(&book)).collect()
    });
    read.await.unwrap_or_default()
}

const fn field_of(field: SortField) -> OrderBy {
    match field {
        SortField::UpdatedAt => OrderBy::UpdatedAt,
        SortField::CreatedAt => OrderBy::CreatedAt,
    }
}

const fn direction_of(direction: SortDirection) -> Order {
    match direction {
        SortDirection::Ascending => Order::Asc,
        SortDirection::Descending => Order::Desc,
    }
}

impl Library for ContentLibrary {
    fn books(
        &self,
        sort: Sort,
        ask: Ask,
    ) -> PortFuture<'_, Result<Loaded<Vec<HomeBook>>, ContentError>> {
        Box::pin(self.page(sort, ask))
    }

    fn saved_list(&self, sort: Sort) -> PortFuture<'_, Vec<HomeBook>> {
        Box::pin(self.stored(sort))
    }

    fn saved<'port>(&'port self, ids: &'port [BookId]) -> PortFuture<'port, Vec<HomeBook>> {
        Box::pin(saved(Arc::clone(&self.content), ids.to_vec()))
    }

    fn by_ids<'port>(
        &'port self,
        ids: &'port [BookId],
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Vec<HomeBook>>, ContentError>> {
        Box::pin(self.asked(ids, ask))
    }

    fn watch_sensitive(&self) -> Watcher<SensitiveContent> {
        Box::new(SensitiveWatch {
            inner: self.content.sensitive_content(),
        })
    }
}

#[derive(Debug)]
struct SensitiveWatch {
    inner: Watch<SensitiveContent>,
}

impl Watching<SensitiveContent> for SensitiveWatch {
    fn current(&self) -> SensitiveContent {
        self.inner.current()
    }

    fn changed(&mut self) -> PortFuture<'_, Option<SensitiveContent>> {
        Box::pin(self.inner.changed())
    }
}
