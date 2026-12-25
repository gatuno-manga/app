//! The books of the home over `content`.

use std::sync::Arc;

use gatuno_content::{
    Content, ContentError, ListQuery, Loaded, Order, OrderBy, SensitiveContent, Watch,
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
        let query = ListQuery {
            limit: SECTION_BOOKS,
            order_by: field_of(sort.field),
            order: direction_of(sort.direction),
            ..ListQuery::default()
        };
        let loaded = self.content.books_asking(&query, ask).await?;
        let books = loaded.value.books.iter().map(HomeBook::from).collect();
        Ok(Loaded {
            value: books,
            origin: loaded.origin,
        })
    }
}

/// The copy on this device, else the details from the server. A failure leaves the book out: it
/// is the one that is not saved (`HOME-O1`).
async fn find(content: Arc<Content>, book: BookId) -> Option<HomeBook> {
    let (store, wanted) = (Arc::clone(&content), book.clone());
    let read = tokio::task::spawn_blocking(move || store.book(&wanted)).await;
    if let Ok(Ok(Some(saved))) = read {
        return Some(HomeBook::from(&saved));
    }
    let details = content.book_details(&book).await.ok()?;
    Some(HomeBook::from(&details.value))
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

    fn book<'port>(&'port self, book: &'port BookId) -> PortFuture<'port, Option<HomeBook>> {
        Box::pin(find(Arc::clone(&self.content), book.clone()))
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
