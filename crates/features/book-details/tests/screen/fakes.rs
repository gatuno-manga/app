//! A screen over ports the test scripts, on a runtime of one thread whose clock is paused.
//!
//! What the server and the cache answer changes at will, an answer can be held back, and once the
//! tasks had their turns ([`Stage::settle`]) nothing is left to run.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::collections::HashMap;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_book_details::Ports;
use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{
    Cause, Changes, Details, Library, PortFuture, Primary, Readings, Reads, State, States, Wake,
    Watcher,
};
use gatuno_content::{
    Book, Chapter, ChapterKind, ChapterPage, ChapterQuery, ContentError, Loaded, Neighbours, Order,
    Origin, ScrapingStatus,
};
use gatuno_core::{Ask, BookId, ChapterId, ErrorCode, Generation, RequestScope};
use gatuno_downloads::State as DownloadState;
use gatuno_progress::{ChapterProgress, Save, Scope, Target};
use gatuno_testkit::block_on_paused;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::common::{akira, chapter, idle};

/// Runs a scenario on one thread.
pub fn play<F: Future>(scenario: F) -> F::Output {
    block_on_paused(scenario).expect("runtime")
}

/// What the server does with a request of one chapter.
#[derive(Debug, Clone)]
pub enum Reply {
    /// It answers.
    Says(Chapter),
    /// It cannot be reached, and nothing is cached.
    Offline,
    /// It fails.
    Fails,
    /// It does not answer in time.
    TimesOut,
    /// It never answers.
    Hangs,
}

/// A lookup the screen made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    /// A page of the list.
    List(Order),
    /// A chapter.
    Chapter(ChapterId),
}

#[derive(Debug)]
struct Script {
    list: Vec<Chapter>,
    origin: Origin,
    replies: HashMap<ChapterId, Reply>,
    cached: HashMap<ChapterId, Chapter>,
    calls: Vec<Call>,
}

/// The library, the progress and the wakes of one screen.
#[derive(Debug)]
struct World {
    script: Mutex<Script>,
    progress: Mutex<Vec<ChapterProgress>>,
    causes: Mutex<Option<UnboundedReceiver<Cause>>>,
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a test sets and asks.
#[derive(Debug)]
pub struct Stage {
    world: Arc<World>,
    wake: UnboundedSender<Cause>,
}

impl Stage {
    /// A book whose list of one page is `list`, answered by `origin`; every chapter is
    /// offline.
    pub fn new(origin: Origin, list: &[Chapter]) -> Self {
        let (wake, causes) = unbounded_channel();
        let script = Script {
            list: list.to_vec(),
            origin,
            replies: HashMap::new(),
            cached: HashMap::new(),
            calls: Vec::new(),
        };
        let world = Arc::new(World {
            script: Mutex::new(script),
            progress: Mutex::new(Vec::new()),
            causes: Mutex::new(Some(causes)),
        });
        Self { world, wake }
    }

    /// Opens the screen.
    pub fn open(&self) -> Screen {
        let ports = Ports {
            library: Arc::<World>::clone(&self.world),
            readings: Arc::<World>::clone(&self.world),
            states: Arc::<World>::clone(&self.world),
            changes: Arc::<World>::clone(&self.world),
        };
        Screen::open(ports, &Handle::current(), akira())
    }

    /// Sets what the server does with a request of chapter `number`.
    pub fn reply(&self, number: u32, reply: Reply) {
        held(&self.world.script)
            .replies
            .insert(chapter(number), reply);
    }

    /// Puts a chapter in the cache.
    pub fn cache(&self, each: Chapter) {
        held(&self.world.script)
            .cached
            .insert(each.chapter_id.clone(), each);
    }

    /// Replaces the list, answered by `origin` from now on.
    pub fn list(&self, origin: Origin, list: &[Chapter]) {
        let mut script = held(&self.world.script);
        script.list = list.to_vec();
        script.origin = origin;
    }

    /// Completes chapter `number`, as the reader does, and wakes the screen.
    pub fn complete(&self, number: u32) {
        let target = Target {
            book: akira(),
            chapter: chapter(number),
            kind: ChapterKind::Image,
            total_pages: Some(10),
        };
        let row = ChapterProgress::after(None, &Save { target, page: 9 });
        held(&self.world.progress).insert(0, row);
        self.wake(Cause::Changed);
    }

    /// Wakes the screen.
    pub fn wake(&self, cause: Cause) {
        self.wake.send(cause).expect("the screen watches");
    }

    /// Lets every task run until all of them wait, and gives the details then.
    pub async fn settle(&self, screen: &Screen) -> Details {
        idle().await;
        match screen.state() {
            State::Loaded(details) => *details,
            other => panic!("not loaded: {other:?}"),
        }
    }

    /// The primary action once every task waits.
    pub async fn action(&self, screen: &Screen) -> Primary {
        self.settle(screen).await.primary
    }

    /// What was asked of the server since the last call.
    pub fn calls(&self) -> Vec<Call> {
        std::mem::take(&mut held(&self.world.script).calls)
    }
}

/// Chapter `number` at its index in `language`, ready.
pub fn text(number: u32, index: f64, language: &str) -> Chapter {
    Chapter {
        chapter_id: chapter(number),
        book_id: akira(),
        title: None,
        index,
        language_code: language.to_owned(),
        kind: ChapterKind::Text,
        status: Some(ScrapingStatus::Ready),
        neighbours: None,
    }
}

/// An English chapter `number`, ready.
pub fn plain(number: u32) -> Chapter {
    text(number, f64::from(number), "en")
}

/// `each`, still processing.
pub fn processing(mut each: Chapter) -> Chapter {
    each.status = Some(ScrapingStatus::Processing);
    each
}

/// Chapter `number` with the chapter that follows it.
pub fn followed(number: u32, next: Option<u32>) -> Chapter {
    let mut each = plain(number);
    each.neighbours = Some(Neighbours {
        previous: None,
        next: next.map(chapter),
    });
    each
}

/// The action that goes on at the start of chapter `number`.
pub fn go_on(number: u32) -> Primary {
    Primary::Continue {
        chapter: chapter(number),
        page: 0,
    }
}

fn ordered(list: &[Chapter], order: Order) -> Vec<Chapter> {
    match order {
        Order::Asc => list.to_vec(),
        Order::Desc => list.iter().rev().cloned().collect(),
    }
}

fn languages(list: &[Chapter]) -> Vec<String> {
    let mut found: Vec<String> = list.iter().map(|each| each.language_code.clone()).collect();
    found.sort();
    found.dedup();
    found
}

impl World {
    fn page(&self, query: &ChapterQuery) -> Loaded<ChapterPage> {
        let mut script = held(&self.script);
        script.calls.push(Call::List(query.order));
        let chapters = ordered(&script.list, query.order);
        let origin = script.origin;
        drop(script);
        let available_languages = languages(&chapters);
        let value = ChapterPage {
            chapters,
            next_cursor: None,
            available_languages,
        };
        Loaded { value, origin }
    }

    fn reply_to(&self, asked: &ChapterId) -> Reply {
        let mut script = held(&self.script);
        script.calls.push(Call::Chapter(asked.clone()));
        script.replies.get(asked).cloned().unwrap_or(Reply::Offline)
    }

    async fn answer(&self, asked: &ChapterId) -> Result<Loaded<Chapter>, ContentError> {
        match self.reply_to(asked) {
            Reply::Says(value) => Ok(Loaded {
                value,
                origin: Origin::Server,
            }),
            Reply::Offline => Err(ContentError::Offline),
            Reply::TimesOut => Err(ContentError::Failed(ErrorCode::Transient)),
            Reply::Fails => Err(ContentError::Failed(ErrorCode::NotFound)),
            Reply::Hangs => std::future::pending().await,
        }
    }
}

fn details_of(book: &BookId) -> Loaded<Book> {
    let value = Book {
        book_id: book.clone(),
        title: "Akira".to_owned(),
        description: None,
        cover: None,
        cover_metadata: None,
        book_type: None,
        publication: None,
        total_chapters: None,
        created_at: None,
        updated_at: None,
        relations: None,
    };
    Loaded {
        value,
        origin: Origin::Server,
    }
}

impl Library for World {
    fn book<'port>(
        &'port self,
        book: &'port BookId,
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        Box::pin(ready(Ok(details_of(book))))
    }

    fn chapters<'port>(
        &'port self,
        query: &'port ChapterQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>> {
        let page = self.page(query);
        let useful = ask != Ask::ServerOnly || page.origin == Origin::Server;
        Box::pin(ready(useful.then_some(page).ok_or(ContentError::Offline)))
    }

    fn chapter<'port>(
        &'port self,
        asked: &'port ChapterId,
    ) -> PortFuture<'port, Result<Loaded<Chapter>, ContentError>> {
        Box::pin(self.answer(asked))
    }

    fn cached_chapter(&self, asked: &ChapterId) -> Option<Chapter> {
        held(&self.script).cached.get(asked).cloned()
    }
}

impl Readings for World {
    fn scope(&self) -> Scope {
        Scope::new(&RequestScope::new(Generation::new(0), None))
    }

    fn of_book(&self, _scope: &Scope, _book: &BookId) -> Reads {
        Reads {
            progress: held(&self.progress).clone(),
            marks: Vec::new(),
        }
    }
}

impl States for World {
    fn of_book(&self, _book: &BookId) -> Vec<(ChapterId, DownloadState)> {
        Vec::new()
    }
}

impl Changes for World {
    fn watch(&self, _book: &BookId) -> Watcher {
        let causes = held(&self.causes).take().expect("one screen per stage");
        Box::new(Causes(causes))
    }
}

#[derive(Debug)]
struct Causes(UnboundedReceiver<Cause>);

impl Wake for Causes {
    fn changed(&mut self) -> PortFuture<'_, Option<Cause>> {
        Box::pin(self.0.recv())
    }
}

/// Holds the store of the progress, as a slow read or write of `SQLite` does, while `work` runs.
pub fn with_store_held<T>(stage: &Stage, work: impl FnOnce() -> T) -> T {
    let store = held(&stage.world.progress);
    let done = work();
    drop(store);
    done
}
