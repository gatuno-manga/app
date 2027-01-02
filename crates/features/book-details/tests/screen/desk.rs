//! The downloads of a scripted screen: what is asked of them is written down, and an answer can
//! be held back.

#![expect(
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_book_details::domain::{Desk, Link, Order, PortFuture, Saved, Turn};
use gatuno_core::{BookId, Generation, RequestScope, UserId};
use gatuno_downloads::{
    ByteCount, DownloadError, Intent, Intents, Listed, Readiness, Request, Selection, Setting,
    State,
};
use tokio::sync::Semaphore;

use super::common::{ADA, chapter};

#[derive(Debug)]
struct Script {
    user: Option<UserId>,
    link: Link,
    records: Vec<Saved>,
    automatic: Setting,
    /// The whole list of the server, or why it is not given.
    list: Result<Vec<Listed>, DownloadError>,
    lists: usize,
    orders: Vec<(Request, Selection)>,
}

/// The downloads of one screen.
#[derive(Debug)]
pub struct FakeDesk {
    script: Mutex<Script>,
    /// The real marks, as every screen shares them.
    intents: Intents,
    /// A permit for each answer that is let through; closed when nothing is held back.
    listing: Arc<Semaphore>,
    turning: Arc<Semaphore>,
}

fn open() -> Arc<Semaphore> {
    Arc::new(Semaphore::new(Semaphore::MAX_PERMITS))
}

impl Default for FakeDesk {
    fn default() -> Self {
        Self {
            script: Mutex::new(Script {
                user: Some(UserId::new(ADA).expect("id")),
                link: Link::Online,
                records: Vec::new(),
                automatic: Setting::Disabled,
                list: Ok(Vec::new()),
                lists: 0,
                orders: Vec::new(),
            }),
            intents: Intents::default(),
            listing: open(),
            turning: open(),
        }
    }
}

/// These chapters, as a target.
pub fn these(numbers: &[u32]) -> Selection {
    Selection::Chapters(numbers.iter().map(|number| chapter(*number)).collect())
}

impl FakeDesk {
    fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Nobody is signed in.
    pub fn as_guest(&self) {
        self.script().user = None;
    }

    /// Whether the server answers.
    pub fn connect(&self, link: Link) {
        self.script().link = link;
    }

    /// The server lists these chapters.
    pub fn list(&self, numbers: &[u32]) {
        let ready = |number: &u32| Listed {
            chapter: chapter(*number),
            readiness: Readiness::Ready,
            language: None,
        };
        self.script().list = Ok(numbers.iter().map(ready).collect());
    }

    /// The server lists these chapters, each in its language.
    pub fn list_in(&self, chapters: &[(u32, &str)]) {
        let ready = |(number, language): &(u32, &str)| Listed {
            chapter: chapter(*number),
            readiness: Readiness::Ready,
            language: Some((*language).to_owned()),
        };
        self.script().list = Ok(chapters.iter().map(ready).collect());
    }

    /// The list of the server fails.
    pub fn list_fails(&self, error: DownloadError) {
        self.script().list = Err(error);
    }

    /// Chapter `number` has a download in `state`, with `size` bytes on disk.
    pub fn hold(&self, number: u32, (state, size): (State, u64)) {
        self.script().records.push(Saved {
            chapter: chapter(number),
            state,
            size: ByteCount::new(size),
        });
    }

    /// The lists asked for from now on wait for [`FakeDesk::let_lists_go`].
    pub fn hold_lists(&self) {
        self.listing.forget_permits(Semaphore::MAX_PERMITS);
    }

    /// Lets the lists that wait go on.
    pub fn let_lists_go(&self) {
        self.listing.add_permits(10);
    }

    /// The changes of the automatic download that turn it on do not end after the write.
    pub fn hold_turns(&self) {
        self.turning.forget_permits(Semaphore::MAX_PERMITS);
    }

    /// What was ordered since the last call.
    pub fn orders(&self) -> Vec<(Request, Selection)> {
        std::mem::take(&mut self.script().orders)
    }

    /// How many times the whole list was asked for.
    pub fn lists(&self) -> usize {
        self.script().lists
    }

    /// The value of the automatic download.
    pub fn setting(&self) -> Setting {
        self.script().automatic
    }

    /// Holds the store of the downloads, as a slow write of `SQLite` does, while `work` runs.
    pub fn with_store_held<T>(&self, work: impl FnOnce() -> T) -> T {
        let store = self.script();
        let done = work();
        drop(store);
        done
    }

    fn count_list(&self) {
        let mut script = self.script();
        script.lists = script.lists.saturating_add(1);
    }

    async fn answer(&self) -> Result<Vec<Listed>, DownloadError> {
        self.count_list();
        let _let_through = self.listing.acquire().await.expect("open");
        self.script().list.clone()
    }

    async fn turn(&self, change: Turn) -> Result<(), DownloadError> {
        self.script().automatic = change.setting;
        match change.setting {
            Setting::Enabled => drop(self.turning.acquire().await.expect("open")),
            Setting::Disabled => (),
        }
        Ok(())
    }
}

/// What an order is still for when it is carried out.
fn wanted(order: &Order) -> Selection {
    match &order.target {
        Selection::Chapters(chapters) => {
            let left = chapters.iter().filter(|each| order.intent.wants(each));
            Selection::Chapters(left.cloned().collect())
        }
        whole @ Selection::Book(_) => whole.clone(),
    }
}

impl Desk for FakeDesk {
    fn scope(&self) -> RequestScope {
        RequestScope::new(Generation::new(0), self.script().user.clone())
    }

    fn begin(&self, asked: (Request, &Selection), book: &BookId) -> Intent {
        self.intents.begin(asked, Some(book))
    }

    fn link(&self) -> Link {
        self.script().link
    }

    fn records(&self, _book: &BookId) -> Vec<Saved> {
        self.script().records.clone()
    }

    fn automatic(&self, _book: &BookId) -> Setting {
        self.script().automatic
    }

    fn listed<'port>(
        &'port self,
        _book: &'port BookId,
    ) -> PortFuture<'port, Result<Vec<Listed>, DownloadError>> {
        Box::pin(self.answer())
    }

    fn apply(&self, order: Order) -> PortFuture<'_, u32> {
        let left = wanted(&order);
        self.script().orders.push((order.asked, left));
        Box::pin(std::future::ready(0))
    }

    fn set_automatic(&self, change: Turn) -> PortFuture<'_, Result<(), DownloadError>> {
        Box::pin(self.turn(change))
    }
}
