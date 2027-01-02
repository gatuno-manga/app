//! Scripted ports: a load that can be held, and values the test changes. Scripted ports live
//! in `tests/`, never in `src/` (`crates/testkit/README.md`).

#![expect(
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_content::{ContentError, Loaded, Origin, SensitiveContent};
use gatuno_core::{Ask, BookId};
use gatuno_home::domain::{
    Accounts, HomeBook, Library, PortFuture, Positions, Reach, Recents, ServerReach, Sort, Watcher,
    Watching,
};
use gatuno_home::{Ports, Screen};
use gatuno_progress::{ProgressError, Reading, UserKey};
use tokio::runtime::Handle;
use tokio::sync::{Semaphore, watch};

use super::common::{ADA, book, user};

/// A value the test sets and a port watches.
#[derive(Debug, Clone)]
pub struct Knob<T> {
    sender: Arc<watch::Sender<T>>,
}

impl<T: Clone + Send + Sync + std::fmt::Debug + 'static> Knob<T> {
    /// A knob at `value`.
    pub fn new(value: T) -> Self {
        Self {
            sender: Arc::new(watch::Sender::new(value)),
        }
    }

    /// Sets the value.
    pub fn set(&self, value: T) {
        self.sender.send_replace(value);
    }

    /// The value.
    pub fn get(&self) -> T {
        self.sender.borrow().clone()
    }

    /// A watcher of the value.
    pub fn watcher(&self) -> Watcher<T> {
        Box::new(Watched {
            receiver: self.sender.subscribe(),
        })
    }

    /// How many watchers are alive.
    pub fn watchers(&self) -> usize {
        self.sender.receiver_count()
    }
}

#[derive(Debug)]
struct Watched<T> {
    receiver: watch::Receiver<T>,
}

impl<T: Clone + Send + Sync + std::fmt::Debug> Watching<T> for Watched<T> {
    fn current(&self) -> T {
        self.receiver.borrow().clone()
    }

    fn changed(&mut self) -> PortFuture<'_, Option<T>> {
        Box::pin(next(&mut self.receiver))
    }
}

async fn next<T: Clone + Send + Sync>(receiver: &mut watch::Receiver<T>) -> Option<T> {
    receiver.changed().await.ok()?;
    Some(receiver.borrow_and_update().clone())
}

/// How the held reads end.
#[derive(Debug)]
pub struct Script {
    /// How a read ends: where the books come from, or why there are none.
    pub answer: Mutex<Result<Origin, ContentError>>,
    /// The reads started.
    pub calls: AtomicUsize,
    /// How far each read of the lists went for the server.
    pub asks: Mutex<Vec<Ask>>,
    /// A read waits for a permit.
    pub hold: Semaphore,
    /// Stops the next read that ends in the middle of the step of its task.
    pub brake: Mutex<Option<Brake>>,
}

/// The side of a read that stops its task: it tells that it is there and waits to go on.
#[derive(Debug)]
pub struct Brake {
    arrived: Sender<()>,
    freed: Receiver<()>,
}

impl Brake {
    fn stop(self) {
        self.arrived.send(()).expect("the test listens");
        self.freed.recv_timeout(LIMIT).expect("the test lets go");
    }
}

/// The side of the test of a [`Brake`].
#[derive(Debug)]
pub struct Stopped {
    arrived: Receiver<()>,
    free: Sender<()>,
}

impl Stopped {
    /// Waits, on this thread, until the task is stopped.
    ///
    /// # Panics
    ///
    /// When it is not in 10 seconds.
    pub fn arrived(&self) {
        self.arrived.recv_timeout(LIMIT).expect("a read ends");
    }

    /// Lets the task go on.
    ///
    /// # Panics
    ///
    /// When it is not stopped any more.
    pub fn resume(&self) {
        self.free.send(()).expect("the task waits");
    }
}

/// Only reached when the code under test is broken.
const LIMIT: Duration = Duration::from_secs(10);

impl Script {
    /// Lets `count` held reads end.
    pub fn release(&self, count: usize) {
        self.hold.add_permits(count);
    }

    /// Stops the task of the next read that ends, before the task goes on to its next wait: where
    /// an abort does not reach it.
    pub fn brake(&self) -> Stopped {
        let ((arrived, told), (free, freed)) = (channel(), channel());
        let brake = Brake { arrived, freed };
        *self.brake.lock().unwrap_or_else(PoisonError::into_inner) = Some(brake);
        Stopped {
            arrived: told,
            free,
        }
    }

    fn stop(&self) {
        let mut brake = self.brake.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = brake.take();
        drop(brake);
        taken.map(Brake::stop).unwrap_or_default();
    }

    fn note(&self, ask: Ask) {
        self.asks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ask);
    }

    /// How far the reads of the lists went for the server, the last `count` ones.
    pub fn last_asks(&self, count: usize) -> Vec<Ask> {
        let asks = self.asks.lock().unwrap_or_else(PoisonError::into_inner);
        asks.iter().rev().take(count).copied().collect()
    }

    /// The reads started so far.
    pub fn started(&self) -> usize {
        self.calls.load(Ordering::Acquire)
    }

    fn answer(&self) -> Result<Origin, ContentError> {
        *self.answer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sets where the next answers come from.
    pub fn answer_from(&self, origin: Origin) {
        *self.answer.lock().unwrap_or_else(PoisonError::into_inner) = Ok(origin);
    }

    /// Makes the next answers fail with `error`.
    pub fn fail_with(&self, error: ContentError) {
        *self.answer.lock().unwrap_or_else(PoisonError::into_inner) = Err(error);
    }
}

/// The scripted books: read number `n` answers the book `n`.
#[derive(Debug)]
struct Books {
    script: Arc<Script>,
    rule: Knob<SensitiveContent>,
}

fn home_book(number: usize) -> HomeBook {
    HomeBook {
        book_id: book(u32::try_from(number).expect("number")),
        title: format!("Book {number}"),
        description: None,
        cover: None,
        book_type: None,
        total_chapters: None,
    }
}

/// The book of an id of the fixtures.
fn numbered(wanted: &BookId) -> HomeBook {
    let tail = wanted.as_str().rsplit('-').next().expect("tail");
    home_book(tail.parse().expect("number"))
}

async fn held(script: Arc<Script>) -> Result<Loaded<Vec<HomeBook>>, ContentError> {
    let number = script
        .calls
        .fetch_add(1, Ordering::AcqRel)
        .saturating_add(1);
    script.hold.acquire().await.expect("open").forget();
    script.stop();
    script.answer().map(|origin| Loaded {
        value: vec![home_book(number)],
        origin,
    })
}

impl Library for Books {
    fn books(
        &self,
        _: Sort,
        ask: Ask,
    ) -> PortFuture<'_, Result<Loaded<Vec<HomeBook>>, ContentError>> {
        self.script.note(ask);
        Box::pin(held(Arc::clone(&self.script)))
    }

    fn saved_list(&self, _: Sort) -> PortFuture<'_, Vec<HomeBook>> {
        Box::pin(std::future::ready(Vec::new()))
    }

    fn saved<'port>(&'port self, _: &'port [BookId]) -> PortFuture<'port, Vec<HomeBook>> {
        Box::pin(std::future::ready(Vec::new()))
    }

    fn by_ids<'port>(
        &'port self,
        ids: &'port [BookId],
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<Vec<HomeBook>>, ContentError>> {
        let loaded = self.script.answer().map(|origin| Loaded {
            value: ids.iter().map(numbered).collect(),
            origin,
        });
        Box::pin(std::future::ready(loaded))
    }

    fn watch_sensitive(&self) -> Watcher<SensitiveContent> {
        self.rule.watcher()
    }
}

/// The recent books of each user: the book numbered as the user, after a hold.
#[derive(Debug)]
struct Held {
    hold: Arc<Semaphore>,
    asked: Arc<AtomicUsize>,
    broken: Arc<AtomicBool>,
}

impl Recents for Held {
    fn recent<'port>(
        &'port self,
        who: &'port UserKey,
    ) -> PortFuture<'port, Result<Vec<BookId>, ProgressError>> {
        Box::pin(recent_held(self, who))
    }
}

async fn recent_held(held: &Held, who: &UserKey) -> Result<Vec<BookId>, ProgressError> {
    held.asked.fetch_add(1, Ordering::AcqRel);
    held.hold.acquire().await.expect("open").forget();
    if held.broken.load(Ordering::Acquire) {
        return Err(ProgressError);
    }
    let number = match who {
        UserKey::Guest => return Ok(Vec::new()),
        UserKey::User(account) if account.as_str() == ADA => 1,
        UserKey::User(_) => 2,
    };
    Ok(vec![book(number)])
}

/// The readings of `progress`: what each user has in each book, and the reads asked for.
#[derive(Debug)]
pub struct Marks {
    /// What a read finds.
    pub kept: Mutex<HashMap<(UserKey, BookId), Reading>>,
    /// Each read: the user and all the books asked for at once.
    pub asked: Mutex<Vec<(UserKey, Vec<BookId>)>>,
    /// A read waits for a permit; there are many until a test takes them.
    pub hold: Semaphore,
    /// A save: the value is how many there were.
    pub saves: Knob<u32>,
}

impl Marks {
    fn new() -> Self {
        Self {
            kept: Mutex::new(HashMap::new()),
            asked: Mutex::new(Vec::new()),
            hold: Semaphore::new(1000),
            saves: Knob::new(0),
        }
    }

    /// `who` is at `chapter` of book `number`.
    pub fn keep(&self, who: &UserKey, (number, chapter): (u32, f64)) {
        let reading = Reading::Chapter {
            number: chapter,
            total: Some(12),
        };
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.insert((who.clone(), book(number)), reading);
    }

    /// A save in the reader.
    pub fn save(&self) {
        self.saves.set(self.saves.get().saturating_add(1));
    }

    /// The reads so far.
    pub fn reads(&self) -> Vec<(UserKey, Vec<BookId>)> {
        let asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.clone()
    }

    fn note_read(&self, who: &UserKey, books: &[BookId]) {
        let mut asked = self.asked.lock().unwrap_or_else(PoisonError::into_inner);
        asked.push((who.clone(), books.to_vec()));
    }

    fn find(&self, who: &UserKey, books: Vec<BookId>) -> HashMap<BookId, Reading> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let one = |book| found(&kept, who, book);
        books.into_iter().filter_map(one).collect()
    }
}

fn found(
    kept: &HashMap<(UserKey, BookId), Reading>,
    who: &UserKey,
    book: BookId,
) -> Option<(BookId, Reading)> {
    let reading = kept.get(&(who.clone(), book.clone())).copied()?;
    Some((book, reading))
}

async fn read_held(
    marks: &Marks,
    who: &UserKey,
    books: Vec<BookId>,
) -> Option<HashMap<BookId, Reading>> {
    marks.note_read(who, &books);
    // Read before the hold: a held read answers what there was when it was asked.
    let answer = marks.find(who, books);
    marks.hold.acquire().await.expect("open").forget();
    Some(answer)
}

#[derive(Debug)]
struct Saved(Watcher<u32>);

impl Watching<()> for Saved {
    fn current(&self) {}

    fn changed(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(next_save(&mut self.0))
    }
}

async fn next_save(saves: &mut Watcher<u32>) -> Option<()> {
    saves.changed().await.map(drop)
}

#[derive(Debug)]
struct Shelf(Arc<Marks>);

impl Positions for Shelf {
    fn readings<'port>(
        &'port self,
        who: &'port UserKey,
        books: Vec<BookId>,
    ) -> PortFuture<'port, Option<HashMap<BookId, Reading>>> {
        Box::pin(read_held(&self.0, who, books))
    }

    fn watch(&self) -> Watcher<()> {
        Box::new(Saved(self.0.saves.watcher()))
    }
}

#[derive(Debug)]
struct Who(Knob<UserKey>);

impl Accounts for Who {
    fn current(&self) -> UserKey {
        self.0.get()
    }

    fn watch(&self) -> Watcher<UserKey> {
        self.0.watcher()
    }
}

/// A user who changed and whose watchers are not told yet.
#[derive(Debug)]
pub struct Untold {
    /// The user now.
    pub now: Knob<UserKey>,
    /// What the watchers see.
    pub told: Knob<UserKey>,
}

impl Accounts for Untold {
    fn current(&self) -> UserKey {
        self.now.get()
    }

    fn watch(&self) -> Watcher<UserKey> {
        self.told.watcher()
    }
}

#[derive(Debug)]
struct Link(Knob<Reach>);

impl ServerReach for Link {
    fn watch(&self) -> Watcher<Reach> {
        self.0.watcher()
    }
}

/// What a test turns.
#[derive(Debug)]
pub struct Controls {
    /// The books.
    pub script: Arc<Script>,
    /// The sensitive-content value.
    pub rule: Knob<SensitiveContent>,
    /// Who is signed in.
    pub who: Knob<UserKey>,
    /// The server.
    pub link: Knob<Reach>,
    /// Lets the held recent reads end.
    pub recents: Arc<Semaphore>,
    /// The recent reads started.
    pub recents_asked: Arc<AtomicUsize>,
    /// Whether the recent reads fail.
    pub recents_broken: Arc<AtomicBool>,
    /// The readings of the cards.
    pub marks: Arc<Marks>,
}

/// The ports of a screen and the controls that drive them. The reads of the lists are held until
/// released; so are the reads of the recent books.
pub fn scripted(origin: Origin, signed: Option<&str>) -> (Ports, Controls) {
    let controls = Controls::new(origin, signed);
    (controls.ports(), controls)
}

impl Controls {
    fn new(origin: Origin, signed: Option<&str>) -> Self {
        let script = Script {
            answer: Mutex::new(Ok(origin)),
            calls: AtomicUsize::new(0),
            asks: Mutex::new(Vec::new()),
            hold: Semaphore::new(0),
            brake: Mutex::new(None),
        };
        Self {
            script: Arc::new(script),
            rule: Knob::new(SensitiveContent::Shown),
            who: Knob::new(signed.map_or(UserKey::Guest, |text| UserKey::User(user(text)))),
            link: Knob::new(Reach::Reachable),
            recents: Arc::new(Semaphore::new(0)),
            recents_asked: Arc::new(AtomicUsize::new(0)),
            recents_broken: Arc::new(AtomicBool::new(false)),
            marks: Arc::new(Marks::new()),
        }
    }

    fn ports(&self) -> Ports {
        let held = Held {
            hold: Arc::clone(&self.recents),
            asked: Arc::clone(&self.recents_asked),
            broken: Arc::clone(&self.recents_broken),
        };
        Ports {
            library: Arc::new(Books {
                script: Arc::clone(&self.script),
                rule: self.rule.clone(),
            }),
            recents: Arc::new(held),
            positions: Arc::new(Shelf(Arc::clone(&self.marks))),
            accounts: Arc::new(Who(self.who.clone())),
            server: Arc::new(Link(self.link.clone())),
        }
    }
}

/// A screen over scripted ports.
pub fn open(ports: &Ports) -> Screen {
    Screen::open(ports, &Handle::current())
}

/// Waits until `count` reads of the lists have started.
///
/// # Panics
///
/// When they do not in 10 seconds.
pub async fn started(script: &Script, count: usize) {
    let counted = || script.started() >= count;
    until_true(counted).await;
}

/// Waits until `count` reads of the recent books have started.
///
/// # Panics
///
/// When they do not in 10 seconds.
pub async fn asked(controls: &Controls, count: usize) {
    let counted = || controls.recents_asked.load(Ordering::Acquire) >= count;
    until_true(counted).await;
}

/// Waits until every watch of the ports is gone.
///
/// # Panics
///
/// When one is still alive after 10 seconds.
pub async fn unwatched(controls: &Controls) {
    let gone = || controls.watchers() == 0;
    until_true(gone).await;
}

async fn until_true(condition: impl Fn() -> bool + Send + Sync) {
    let wait = spin(&condition);
    tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("it happens");
}

async fn spin(condition: &(impl Fn() -> bool + Send + Sync)) {
    while !condition() {
        tokio::task::yield_now().await;
    }
}

/// Waits a little, so that what should not happen has had its chance.
pub async fn quiet() {
    tokio::time::sleep(Duration::from_millis(200)).await;
}

impl Controls {
    /// How many watchers of the ports are alive.
    pub fn watchers(&self) -> usize {
        [
            self.link.watchers(),
            self.rule.watchers(),
            self.who.watchers(),
            self.marks.saves.watchers(),
        ]
        .into_iter()
        .sum()
    }
}
