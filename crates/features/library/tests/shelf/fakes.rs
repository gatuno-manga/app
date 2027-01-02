//! The ports of a scripted page, and the items it shows.

#![expect(
    clippy::must_use_candidate,
    clippy::missing_panics_doc,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use gatuno_content::BookFace;
use gatuno_core::{BookId, Generation, RequestScope, UserId};
use gatuno_downloads::{BookHolding, ByteCount, Intent, Intents, Request, State as Download};
use gatuno_library::domain::{
    Cause, Changes, Item, Link, Order, Page, PortFuture, Shelf, State, Unreadable, Wake, Watcher,
};
use gatuno_library::{Ports, Screen};
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::time::timeout;

/// A signed-in user.
pub const ADA: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// The id of a user.
pub fn user(text: &str) -> UserId {
    UserId::new(text).expect("id")
}

/// The id of book `number`.
pub fn book(number: u32) -> BookId {
    BookId::new(&format!("b0000000-0000-4000-8000-{number:012}")).expect("id")
}

/// Runs a scenario on a runtime.
pub fn run<F: Future>(scenario: F) -> F::Output {
    gatuno_testkit::block_on(scenario).expect("runtime")
}

/// Waits for a page that `wanted` holds for.
pub async fn until(screen: &Screen, wanted: impl Fn(&Page) -> bool + Send + Sync) -> Page {
    let mut states = screen.watch();
    let found = states.wait_for(|state| matches!(state, State::Loaded(page) if wanted(page)));
    let found = timeout(Duration::from_secs(10), found).await;
    let state = found.expect("in time").expect("open").clone();
    match state {
        State::Loaded(page) => *page,
        State::Loading | State::Failed => panic!("not a page"),
    }
}

/// Book `number`, called `title`, of 10 chapters, with these many chapters in each state and this
/// size in bytes.
pub fn item((number, title): (u32, &str), parts: &[(Download, u32)], size: u64) -> Item {
    let mut holding = BookHolding::empty(book(number));
    for (state, chapters) in parts {
        holding.add((*state, *chapters), ByteCount::default());
    }
    holding.size = ByteCount::new(size);
    Item {
        face: Some(BookFace {
            book_id: book(number),
            title: title.to_owned(),
            cover: None,
            total_chapters: Some(10),
        }),
        holding,
    }
}

#[derive(Debug)]
struct Script {
    generation: u64,
    user: Option<UserId>,
    items: Result<Vec<Item>, Unreadable>,
    reads: u32,
    orders: Vec<(Request, Option<BookId>, Option<UserId>)>,
    failing: u32,
    reading: Reading,
    /// The reads up to this one answer though reads are held.
    passed: u32,
    /// Who signs in, with what, right before a read asks for the session.
    first: Option<(UserId, Vec<Item>)>,
    /// Who signs in right after the session is asked for the second time in a read.
    next: Option<(u32, UserId)>,
}

/// Whether a read answers at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    Free,
    Held,
}

/// The downloads of one page.
#[derive(Debug)]
pub struct FakeShelf {
    script: Mutex<Script>,
    /// Told when reads are not held any more.
    let_read: Condvar,
    intents: Intents,
    /// A permit for each order let through; open unless a test holds them.
    gate: Semaphore,
    /// Each order that ended.
    ended: watch::Sender<usize>,
    /// Each read that started.
    started: watch::Sender<u32>,
    causes: Mutex<Option<mpsc::UnboundedSender<Cause>>>,
}

impl FakeShelf {
    /// A guest with `items`.
    pub fn with(items: Vec<Item>) -> Arc<Self> {
        Arc::new(Self {
            script: Mutex::new(Script {
                generation: 0,
                user: None,
                items: Ok(items),
                reads: 0,
                orders: Vec::new(),
                failing: 0,
                reading: Reading::Free,
                passed: 0,
                first: None,
                next: None,
            }),
            let_read: Condvar::new(),
            intents: Intents::default(),
            gate: Semaphore::new(Semaphore::MAX_PERMITS),
            ended: watch::Sender::new(0),
            started: watch::Sender::new(0),
            causes: Mutex::new(None),
        })
    }

    /// The ports of a page over this.
    pub fn ports(self: &Arc<Self>) -> Ports {
        Ports {
            shelf: Arc::<Self>::clone(self),
            changes: Arc::new(Wakes(Arc::clone(self))),
        }
    }

    fn script(&self) -> MutexGuard<'_, Script> {
        self.script.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next reads answer `items`. Nobody is told.
    pub fn set(&self, items: Result<Vec<Item>, Unreadable>) {
        self.script().items = items;
    }

    fn sender(&self) -> mpsc::UnboundedSender<Cause> {
        let causes = self.causes.lock().unwrap_or_else(PoisonError::into_inner);
        causes.clone().expect("a watch")
    }

    /// Tells the page of a change.
    pub fn tell(&self, cause: Cause) {
        self.sender().send(cause).expect("a page that listens");
    }

    /// Another user, with `items`. Nobody is told.
    pub fn sign_in(&self, next: Option<UserId>, items: Vec<Item>) {
        let mut script = self.script();
        script.generation = script.generation.saturating_add(1);
        script.user = next;
        script.items = Ok(items);
        drop(script);
    }

    /// `next` signs in just before the next read, so that nothing looks at the user in between.
    pub fn sign_in_as_a_read_begins(&self, next: UserId, items: Vec<Item>) {
        self.script().first = Some((next, items));
    }

    /// `next` signs in between the last look a read takes at the session and its answer.
    pub fn sign_in_as_a_read_ends(&self, next: UserId) {
        self.script().next = Some((0, next));
    }

    /// Reads that start from now on have their answer and do not give it, until
    /// [`FakeShelf::release_reads`].
    pub fn hold_reads(&self) {
        self.script().reading = Reading::Held;
    }

    /// Lets the read that is held answer, and holds the next one.
    pub fn hold_next_read(&self) {
        let mut script = self.script();
        script.passed = script.reads;
        drop(script);
        self.let_read.notify_all();
    }

    /// Lets the reads that are held, and the next ones, answer.
    pub fn release_reads(&self) {
        self.script().reading = Reading::Free;
        self.let_read.notify_all();
    }

    /// Waits until a read after the first `before` started.
    pub async fn another_read(&self, before: u32) {
        let mut started = self.started.subscribe();
        let _seen = started.wait_for(|reads| *reads > before).await;
    }

    /// Waits until the page watches nothing: the task that reads is over.
    pub async fn unwatched(&self) {
        let sender = self.sender();
        let over = timeout(Duration::from_secs(10), sender.closed());
        over.await.expect("the page stops watching");
    }

    /// The next order leaves this many chapters as they were, and every one after it none.
    pub fn fail_once(&self, chapters: u32) {
        self.script().failing = chapters;
    }

    /// Counts a read, and answers its number and what it finds.
    fn read(&self) -> (u32, Result<Vec<Item>, Unreadable>) {
        let mut script = self.script();
        script.reads = script.reads.saturating_add(1);
        (script.reads, script.items.clone())
    }

    /// How often the records were read.
    pub fn reads(&self) -> u32 {
        self.script().reads
    }

    /// Orders wait for [`FakeShelf::release`].
    pub fn hold(&self) {
        self.gate.forget_permits(Semaphore::MAX_PERMITS);
    }

    /// Lets the orders go on.
    pub fn release(&self) {
        self.gate.add_permits(10);
    }

    /// Waits until `count` orders ended, and answers them with the user of each.
    pub async fn orders(&self, count: usize) -> Vec<(Request, Option<BookId>, Option<UserId>)> {
        let mut ended = self.ended.subscribe();
        let _seen = ended.wait_for(|done| *done >= count).await.expect("open");
        self.script().orders.clone()
    }

    async fn carry_out(&self, order: Order) -> u32 {
        let _let_through = self.gate.acquire().await.expect("open");
        let mut script = self.script();
        let user = order.scope.user_id().cloned();
        script.orders.push((order.asked, order.book, user));
        let failed = std::mem::take(&mut script.failing);
        drop(script);
        self.ended
            .send_modify(|done| *done = done.saturating_add(1));
        failed
    }
}

impl Shelf for FakeShelf {
    fn scope(&self) -> RequestScope {
        let first = self.script().first.take();
        let signs_in = |(next, items)| self.sign_in(Some(next), items);
        first.map(signs_in).unwrap_or_default();
        let mut script = self.script();
        let scope = RequestScope::new(Generation::new(script.generation), script.user.clone());
        let asked = script.next.take();
        match asked {
            Some((0, next)) => script.next = Some((1, next)),
            Some((_, next)) => script.user = Some(next),
            None => (),
        }
        drop(script);
        scope
    }

    fn user(&self) -> Option<UserId> {
        self.script().user.clone()
    }

    fn link(&self) -> Link {
        Link::Online
    }

    fn items(&self, _scope: &RequestScope) -> Result<Vec<Item>, Unreadable> {
        let (number, answer) = self.read();
        self.started.send_replace(number);
        let held = |script: &mut Script| script.reading == Reading::Held && number > script.passed;
        let freed = self.let_read.wait_while(self.script(), held);
        drop(freed.unwrap_or_else(PoisonError::into_inner));
        answer
    }

    fn free(&self) -> Option<ByteCount> {
        Some(ByteCount::new(5_000_000_000))
    }

    fn begin(&self, asked: Request, _book: Option<&BookId>) -> Intent {
        self.intents.begin_all(asked)
    }

    fn apply(&self, order: Order) -> PortFuture<'_, u32> {
        Box::pin(self.carry_out(order))
    }
}

#[derive(Debug)]
struct Wakes(Arc<FakeShelf>);

impl Changes for Wakes {
    fn watch(&self) -> Watcher {
        let (sender, receiver) = mpsc::unbounded_channel();
        let mut causes = self.0.causes.lock().unwrap_or_else(PoisonError::into_inner);
        *causes = Some(sender);
        drop(causes);
        Box::new(Waking(receiver))
    }
}

#[derive(Debug)]
struct Waking(mpsc::UnboundedReceiver<Cause>);

impl Wake for Waking {
    fn changed(&mut self) -> PortFuture<'_, Option<Cause>> {
        Box::pin(self.0.recv())
    }
}
