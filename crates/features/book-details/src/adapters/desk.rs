//! The port of the download actions, over `downloads`.

use std::sync::Arc;

use gatuno_core::{BookId, RequestScope};
use gatuno_downloads::{
    Asking, AutoDownload, DownloadError, Downloads, Intent, Listed, Owner, Record, Request,
    Selection, Setting,
};
use gatuno_http::{Http, Reachability};
use gatuno_session::Session;
use tokio::task::{JoinHandle, spawn_blocking};

use crate::domain::{Desk, Link, Order, PortFuture, Saved, Turn};

/// Reads and changes the downloads of a book through [`Downloads`] and [`AutoDownload`].
#[derive(Debug, Clone)]
pub struct DownloadDesk {
    /// The records.
    pub downloads: Arc<Downloads>,
    /// The per-book automatic download.
    pub automatic: Arc<AutoDownload>,
    /// The session, whose scope an order is held to.
    pub session: Arc<Session>,
    /// The client, which says whether the server answers.
    pub http: Arc<Http>,
}

fn saved(record: Record) -> Saved {
    Saved {
        size: record.size(),
        chapter: record.chapter,
        state: record.state,
    }
}

/// Carries `order` out, and answers how many chapters it could not change. A store that cannot
/// say what the book holds counts as one.
fn carry_out(desk: &DownloadDesk, order: &Order) -> u32 {
    let goes_on = || order.scope.is_current(&desk.session.scope());
    let owner = Owner::of(order.scope.user_id());
    let asking = Asking {
        asked: order.asked,
        owner: &owner,
        intent: &order.intent,
    };
    let chapters = match &order.target {
        Selection::Chapters(chapters) => Ok(chapters.clone()),
        Selection::Book(book) => desk.downloads.recorded(book),
        Selection::Language { book, language } => desk.downloads.recorded_in(book, language),
    };
    let done = chapters.map(|each| desk.downloads.apply_each((&asking, &each), goes_on));
    done.map_or(1, |bulk| bulk.failed)
}

/// Waits for the pauses and the deletes asked for before `order`, by any screen (#864), and carries
/// it out. One write of the store for each chapter: thousands of them would hold a worker of the
/// runtime for as long.
async fn in_turn(desk: DownloadDesk, order: Order) -> u32 {
    order.intent.after_stops().await;
    finished(spawn_blocking(move || carry_out(&desk, &order))).await
}

/// The answer of the thread that did the work; one that died changed nothing it can tell of.
async fn finished(work: JoinHandle<u32>) -> u32 {
    work.await.unwrap_or(1)
}

async fn turn(desk: &DownloadDesk, change: Turn) -> Result<(), DownloadError> {
    if !change.scope.is_current(&desk.session.scope()) {
        return Ok(());
    }
    desk.automatic.set(&change.book, change.setting).await
}

impl Desk for DownloadDesk {
    fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    fn begin(&self, asked: (Request, &Selection), book: &BookId) -> Intent {
        self.downloads.begin(asked, Some(book))
    }

    fn link(&self) -> Link {
        match self.http.reachability().current() {
            Reachability::Reachable => Link::Online,
            Reachability::Unreachable => Link::Offline,
        }
    }

    fn records(&self, book: &BookId) -> Vec<Saved> {
        // A store that cannot answer shows no download, not an error.
        let records = self.downloads.records_of(book).unwrap_or_default();
        records.into_iter().map(saved).collect()
    }

    fn automatic(&self, book: &BookId) -> Setting {
        self.automatic.setting(book).unwrap_or_default()
    }

    fn listed<'port>(
        &'port self,
        book: &'port BookId,
    ) -> PortFuture<'port, Result<Vec<Listed>, DownloadError>> {
        Box::pin(self.downloads.listed(book))
    }

    fn apply(&self, order: Order) -> PortFuture<'_, u32> {
        Box::pin(in_turn(self.clone(), order))
    }

    fn set_automatic(&self, change: Turn) -> PortFuture<'_, Result<(), DownloadError>> {
        Box::pin(turn(self, change))
    }
}
