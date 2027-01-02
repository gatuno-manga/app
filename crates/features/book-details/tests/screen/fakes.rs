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
    Cause, Changes, Desk, Details, Library, PortFuture, Primary, Readings, Reads, State, Wake,
    Watcher,
};
use gatuno_content::{
    Book, Chapter, ChapterKind, ChapterPage, ChapterQuery, ContentError, LanguageCount, Loaded,
    Neighbours, Order, Origin, ScrapingStatus, ServerRead,
};
use gatuno_core::{Ask, BookId, ChapterId, ErrorCode, RequestScope};
use gatuno_progress::{
    BookPosition, ChapterProgress, ReachedChapter, ReadMark, Save, Scope, SyncState, Target,
};
use gatuno_testkit::block_on_paused;
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::common::{akira, chapter, idle};
use super::desk::FakeDesk;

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
    /// The pages after the first.
    later: Vec<Vec<Chapter>>,
    /// Why the server gives no later page, when it does not. They are saved on the device.
    silence: Option<ContentError>,
    /// Where the details of the book come from.
    book: Origin,
    asks: Vec<Ask>,
    origin: Origin,
    replies: HashMap<ChapterId, Reply>,
    cached: HashMap<ChapterId, Chapter>,
    calls: Vec<Call>,
    languages: Languages,
}

/// What is said of the languages of the book.
#[derive(Debug, Default)]
struct Languages {
    /// The choice of this device, and every one kept since it was last asked.
    chosen: Option<String>,
    kept: Vec<Option<String>>,
    /// The chapters per language the details of the book count.
    counts: Vec<(String, u32)>,
    /// The languages the list says the book has, in place of those of its chapters.
    available: Option<Vec<String>>,
    /// The language of each page asked for.
    listed: Vec<Option<String>>,
    /// The chapters the server gives when asked for them by id, and every such request.
    by_id: HashMap<ChapterId, Chapter>,
    asked_by_id: Vec<Vec<ChapterId>>,
    /// The order whose pages fail.
    failing: Option<Order>,
}

/// The library, the progress and the wakes of one screen.
#[derive(Debug)]
struct World {
    /// The downloads, which also say who the user is.
    desk: Arc<FakeDesk>,
    script: Mutex<Script>,
    progress: Mutex<Vec<ChapterProgress>>,
    /// The read marks of this device, and what the server says of the position in the book.
    marks: Mutex<Vec<ReadMark>>,
    position: Mutex<Option<BookPosition>>,
    causes: Mutex<Option<UnboundedReceiver<Cause>>>,
}

fn held<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a test sets and asks.
#[derive(Debug)]
pub struct Stage {
    world: Arc<World>,
    /// The downloads of the book.
    pub desk: Arc<FakeDesk>,
    wake: UnboundedSender<Cause>,
}

impl Stage {
    /// A book whose list of one page is `list`, answered by `origin`; every chapter is
    /// offline.
    pub fn new(origin: Origin, list: &[Chapter]) -> Self {
        Self::over(Arc::new(FakeDesk::default()), origin, list)
    }

    /// Another screen of the same book on the same device: the downloads are the same.
    #[must_use]
    pub fn beside(&self, list: &[Chapter]) -> Self {
        Self::over(Arc::clone(&self.desk), Origin::Server, list)
    }

    fn over(desk: Arc<FakeDesk>, origin: Origin, list: &[Chapter]) -> Self {
        let (wake, causes) = unbounded_channel();
        let script = Script {
            list: list.to_vec(),
            later: Vec::new(),
            silence: None,
            book: Origin::Server,
            asks: Vec::new(),
            origin,
            replies: HashMap::new(),
            cached: HashMap::new(),
            calls: Vec::new(),
            languages: Languages::default(),
        };
        let world = Arc::new(World {
            desk: Arc::clone(&desk),
            script: Mutex::new(script),
            progress: Mutex::new(Vec::new()),
            marks: Mutex::new(Vec::new()),
            position: Mutex::new(None),
            causes: Mutex::new(Some(causes)),
        });
        Self { world, desk, wake }
    }

    /// The pages of the list after the first.
    pub fn later(&self, pages: &[Vec<Chapter>]) {
        held(&self.world.script).later = pages.to_vec();
    }

    /// The server gives the later pages, or fails them with `silence`.
    pub fn later_pages_fail(&self, silence: Option<ContentError>) {
        held(&self.world.script).silence = silence;
    }

    /// Where the details of the book come from.
    pub fn book_from(&self, origin: Origin) {
        held(&self.world.script).book = origin;
    }

    /// How far the reads of the book and of the pages went for the server, since the last call.
    pub fn asks(&self) -> Vec<Ask> {
        std::mem::take(&mut held(&self.world.script).asks)
    }

    /// The device already has `language` chosen.
    pub fn choose(&self, language: &str) {
        held(&self.world.script).languages.chosen = Some(language.to_owned());
    }

    /// The choices kept since the last call.
    pub fn kept(&self) -> Vec<Option<String>> {
        std::mem::take(&mut held(&self.world.script).languages.kept)
    }

    /// The details of the book count these chapters per language.
    pub fn counts(&self, counts: &[(&str, u32)]) {
        let owned = counts
            .iter()
            .map(|(code, many)| ((*code).to_owned(), *many));
        held(&self.world.script).languages.counts = owned.collect();
    }

    /// The list says the book has these languages from now on.
    pub fn available(&self, languages: &[&str]) {
        let owned = languages.iter().map(|each| (*each).to_owned());
        held(&self.world.script).languages.available = Some(owned.collect());
    }

    /// The language of each page asked for since the last call.
    pub fn languages_asked(&self) -> Vec<Option<String>> {
        std::mem::take(&mut held(&self.world.script).languages.listed)
    }

    /// The server says chapter `number` of `language` was read last, and `read` of the `total`
    /// chapters of that language are.
    pub fn reached(&self, (number, language): (u32, &str), (read, total): (u32, u32)) {
        let chapter = ReachedChapter {
            chapter: chapter(number),
            number: Some(f64::from(number)),
            language: Some(language.to_owned()),
            total: Some(total),
        };
        *held(&self.world.position) = Some(BookPosition {
            chapter: Some(chapter),
            chapters: Some(total),
            read,
        });
    }

    /// Chapter `number` is marked read on this device.
    pub fn mark(&self, number: u32) {
        held(&self.world.marks).push(ReadMark {
            book: akira(),
            chapter: chapter(number),
            revision: 1,
            sync: SyncState::Unsynced,
            server_stamp: None,
        });
    }

    /// The server fails every page asked for in `order`, none with none.
    pub fn fail_pages(&self, order: Option<Order>) {
        held(&self.world.script).languages.failing = order;
    }

    /// The server gives `each` when it is asked for by its id.
    pub fn has(&self, each: Chapter) {
        let mut script = held(&self.world.script);
        script.languages.by_id.insert(each.chapter_id.clone(), each);
    }

    /// The chapters of each request by id since the last call.
    pub fn asked_by_id(&self) -> Vec<Vec<ChapterId>> {
        std::mem::take(&mut held(&self.world.script).languages.asked_by_id)
    }

    /// Opens the screen.
    pub fn open(&self) -> Screen {
        let ports = Ports {
            library: Arc::<World>::clone(&self.world),
            readings: Arc::<World>::clone(&self.world),
            desk: Arc::<FakeDesk>::clone(&self.desk),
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
        let row = ChapterProgress::after(
            None,
            &Save {
                target,
                page: 9,
                furthest: 9,
            },
        );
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
        server_read: ServerRead::Unknown,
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
    /// The page of the cursor, which is its number; the first has none.
    fn page(&self, query: &ChapterQuery, ask: Ask) -> Result<Loaded<ChapterPage>, ContentError> {
        let mut script = held(&self.script);
        script.calls.push(Call::List(query.order));
        script.asks.push(ask);
        let asked = query.cursor.as_ref().and_then(|cursor| cursor.parse().ok());
        let number: usize = asked.unwrap_or(0);
        let (mut list, origin, error) = page_of(&script, number);
        let more = number < script.later.len();
        script.languages.listed.push(query.language_code.clone());
        failed(&script, query.order)?;
        let available = script
            .languages
            .available
            .clone()
            .unwrap_or_else(|| languages_of(&script));
        drop(script);
        of_language(&mut list, query);
        let useful = ask != Ask::ServerOnly || origin == Origin::Server;
        let chapters = ordered(&list, query.order);
        let value = ChapterPage {
            available_languages: available,
            chapters,
            next_cursor: more.then(|| number.saturating_add(1).to_string()),
        };
        useful.then_some(Loaded { value, origin }).ok_or(error)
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

/// The languages of every chapter the server has.
fn languages_of(script: &Script) -> Vec<String> {
    let every = script.list.iter().chain(script.later.iter().flatten());
    languages(&every.cloned().collect::<Vec<_>>())
}

/// Keeps the chapters the query asks for.
fn of_language(list: &mut Vec<Chapter>, query: &ChapterQuery) {
    let wanted = query.language_code.as_ref();
    list.retain(|each| wanted.is_none_or(|code| each.language_code == *code));
}

/// The failure of a page of an order that fails.
fn failed(script: &Script, order: Order) -> Result<(), ContentError> {
    let fails = script.languages.failing == Some(order);
    let error = ContentError::Failed(ErrorCode::NotFound);
    (!fails).then_some(()).ok_or(error)
}

/// The chapters of page `number` from 0, where they come from, and why not from the server.
fn page_of(script: &Script, number: usize) -> (Vec<Chapter>, Origin, ContentError) {
    if number == 0 {
        return (script.list.clone(), script.origin, ContentError::Offline);
    }
    let page = script.later.get(number.saturating_sub(1));
    let origin = script.silence.map_or(Origin::Server, |_| Origin::Cache);
    let error = script.silence.unwrap_or(ContentError::Offline);
    (page.cloned().unwrap_or_default(), origin, error)
}

fn reading_of(counts: &[(String, u32)]) -> gatuno_content::ListProgress {
    let counted = counts.iter().map(|(language, count)| LanguageCount {
        language: language.clone(),
        count: *count,
    });
    gatuno_content::ListProgress {
        chapters_per_language: Some(counted.collect()),
        reading: None,
    }
}

fn details_of(book: &BookId, origin: Origin, counts: &[(String, u32)]) -> Loaded<Book> {
    let value = Book {
        book_id: book.clone(),
        title: "Akira".to_owned(),
        description: None,
        cover: None,
        cover_metadata: None,
        book_type: None,
        publication: None,
        original_language: None,
        total_chapters: None,
        created_at: None,
        updated_at: None,
        relations: None,
        list_progress: reading_of(counts),
    };
    Loaded { value, origin }
}

impl Library for World {
    fn book<'port>(
        &'port self,
        book: &'port BookId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        let mut script = held(&self.script);
        script.asks.push(ask);
        let origin = script.book;
        let counts = script.languages.counts.clone();
        drop(script);
        let useful = ask != Ask::ServerOnly || origin == Origin::Server;
        let found = useful.then(|| details_of(book, origin, &counts));
        Box::pin(ready(found.ok_or(ContentError::Offline)))
    }

    fn chapters<'port>(
        &'port self,
        query: &'port ChapterQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>> {
        Box::pin(ready(self.page(query, ask)))
    }

    fn chapter<'port>(
        &'port self,
        asked: &'port ChapterId,
    ) -> PortFuture<'port, Result<Loaded<Chapter>, ContentError>> {
        Box::pin(self.answer(asked))
    }

    fn chapters_by_ids<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Vec<Chapter>, ContentError>> {
        let mut script = held(&self.script);
        script.languages.asked_by_id.push(ids.to_vec());
        let known = ids
            .iter()
            .filter_map(|each| script.languages.by_id.get(each));
        let found = known.cloned().collect();
        drop(script);
        Box::pin(ready(Ok(found)))
    }

    fn cached_chapter(&self, asked: &ChapterId) -> Option<Chapter> {
        held(&self.script).cached.get(asked).cloned()
    }

    fn chosen_language(&self, _book: &BookId) -> Option<String> {
        held(&self.script).languages.chosen.clone()
    }

    fn choose_language(&self, _scope: &RequestScope, choice: (&BookId, Option<&str>)) {
        let (_, language) = choice;
        let mut script = held(&self.script);
        script.languages.chosen = language.map(str::to_owned);
        script.languages.kept.push(language.map(str::to_owned));
    }
}

impl Readings for World {
    fn scope(&self) -> Scope {
        Scope::new(&self.desk.scope())
    }

    fn of_book(&self, _scope: &Scope, _book: &BookId) -> Reads {
        Reads {
            progress: held(&self.progress).clone(),
            marks: held(&self.marks).clone(),
            position: held(&self.position).clone(),
        }
    }

    fn forget(&self, _scope: &Scope, _marks: &[ReadMark]) {}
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
