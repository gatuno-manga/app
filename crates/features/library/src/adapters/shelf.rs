//! The port of the page, over `downloads`, the cached books of `content`, the session and the client.

use std::collections::HashMap;
use std::sync::Arc;

use gatuno_content::{BookFace, Content};
use gatuno_core::{BookId, ChapterId, RequestScope, UserId};
use gatuno_downloads::{
    Asking, BookHolding, Bulk, ByteCount, Downloads, Intent, Owner, Request, Selection,
};
use gatuno_http::{Http, Reachability};
use gatuno_session::Session;
use tokio::task::spawn_blocking;

use crate::domain::{Item, Link, Order, PortFuture, Shelf, Unreadable};

/// How many chapters an order changes before who watches is told: a delete of thousands shows the
/// books go one after the other.
const BATCH: usize = 100;

/// Reads and changes the downloads of the user.
#[derive(Debug, Clone)]
pub struct DownloadShelf {
    /// The records.
    pub downloads: Arc<Downloads>,
    /// The titles and covers.
    pub content: Arc<Content>,
    /// The session.
    pub session: Arc<Session>,
    /// The client, which says whether the server answers.
    pub http: Arc<Http>,
}

impl DownloadShelf {
    /// The titles and covers this device has of `holdings`. A cache that cannot be read hides no
    /// download: the rows show without a title.
    fn faces(&self, holdings: &[BookHolding]) -> HashMap<BookId, BookFace> {
        let books: Vec<BookId> = holdings.iter().map(|each| each.book.clone()).collect();
        let found = self.content.faces(&books).unwrap_or_default();
        found
            .into_iter()
            .map(|face| (face.book_id.clone(), face))
            .collect()
    }

    /// Carries `order` out, and answers how many chapters it could not change. A store that cannot
    /// say which there are counts as one.
    fn carry_out(&self, order: &Order) -> u32 {
        let owner = Owner::of(order.scope.user_id());
        let asking = Asking {
            asked: order.asked,
            owner: &owner,
            intent: &order.intent,
        };
        let goes_on = || order.scope.is_current(&self.session.scope());
        let batch =
            |chapters: &[ChapterId]| self.downloads.apply_each((&asking, chapters), goes_on);
        let target = (&owner, order.book.as_ref());
        let found = self.downloads.fitting(target, order.asked);
        found.map_or(1, |all| all.chunks(BATCH).map(batch).fold(0, failures))
    }
}

const fn failures(before: u32, bulk: Bulk) -> u32 {
    before.saturating_add(bulk.failed)
}

/// Waits for the pauses and the deletes asked for before `order`, by any screen (#864), and carries
/// it out on a thread that may block: it writes the store once for each chapter.
async fn in_turn(shelf: DownloadShelf, order: Order) -> u32 {
    order.intent.after_stops().await;
    let work = spawn_blocking(move || shelf.carry_out(&order));
    // A thread that died changed nothing it can tell of.
    work.await.unwrap_or(1)
}

impl Shelf for DownloadShelf {
    fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    fn user(&self) -> Option<UserId> {
        self.session.auth_state().current().user_id().cloned()
    }

    fn link(&self) -> Link {
        match self.http.reachability().current() {
            Reachability::Reachable => Link::Online,
            Reachability::Unreachable => Link::Offline,
        }
    }

    fn items(&self, scope: &RequestScope) -> Result<Vec<Item>, Unreadable> {
        let owner = Owner::of(scope.user_id());
        let holdings = self.downloads.by_book(&owner).map_err(|_| Unreadable)?;
        let mut faces = self.faces(&holdings);
        let item = |holding: BookHolding| Item {
            face: faces.remove(&holding.book),
            holding,
        };
        Ok(holdings.into_iter().map(item).collect())
    }

    fn free(&self) -> Option<ByteCount> {
        self.downloads.free_space()
    }

    fn begin(&self, asked: Request, book: Option<&BookId>) -> Intent {
        let whole = book.cloned().map(Selection::Book);
        whole.map_or_else(
            || self.downloads.begin_all(asked),
            |whole| self.downloads.begin((asked, &whole), None),
        )
    }

    fn apply(&self, order: Order) -> PortFuture<'_, u32> {
        Box::pin(in_turn(self.clone(), order))
    }
}
