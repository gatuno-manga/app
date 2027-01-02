//! What the tests share: the screen over the real content object, on a fake book repository.

use std::collections::HashMap;
use std::future::Future;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_browse::Browse;
use gatuno_browse::adapters::{ContentBooks, ContentLabels, StoredLayout};
use gatuno_browse::application::{Layouts, Ports, Screen};
use gatuno_browse::domain::{
    LabelKind, LayoutStore, Load, Opening, Positions, Query, Reach, Scope, ServerReach, Sheet,
    State, Watcher, Watching,
};
use gatuno_content::domain::PortFuture;
use gatuno_content::{
    Book, BookPage, BookRepository, CacheError, ChapterRepository, Content, ContentError,
    LabelRepository, ListQuery, Loaded, Named, Order, OrderBy, Origin, Relations, Repositories,
    SensitiveContent,
};
use gatuno_core::{Ask, BookId, Generation, RequestScope, UserId};
use gatuno_preferences::Settings;
use gatuno_progress::{Reading, UserKey};
use gatuno_store::Migrations;
use gatuno_testkit::time::advance;
use gatuno_testkit::{FakeSecretStore, block_on_paused, in_memory_store};
use tokio::runtime::Handle;
use tokio::sync::{Semaphore, watch};

/// How many books the fake server holds, titled "Book 01" and on.
pub const CATALOGUE: u32 = 45;

fn locked<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The id of the book `number` of the catalogue.
///
/// # Panics
/// When the text is no id, which fails the test.
#[must_use]
pub fn book_id(number: u32) -> BookId {
    BookId::new(&format!("123e4567-e89b-12d3-a456-{number:012}")).expect("id")
}

/// The book `number` of the catalogue, with the sensitive-content `classes`.
fn book(number: u32, classes: &[&str]) -> Book {
    Book {
        book_id: book_id(number),
        title: format!("Book {number:02}"),
        description: None,
        cover: None,
        cover_metadata: None,
        book_type: None,
        publication: Some(2000_u32.saturating_add(number)),
        original_language: None,
        total_chapters: Some(number),
        created_at: None,
        updated_at: None,
        relations: Some(Relations {
            sensitive_content: classes.iter().map(|&class| class.to_owned()).collect(),
            ..Relations::default()
        }),
        list_progress: gatuno_content::ListProgress::default(),
    }
}

/// A fake server: books 1 to [`CATALOGUE`], added in that order.
#[derive(Debug)]
pub struct FakeServer {
    seen: Mutex<Vec<ListQuery>>,
    asks: Mutex<Vec<Ask>>,
    slow: Mutex<Vec<(String, Duration)>>,
    failure: Mutex<Option<(u32, ContentError)>>,
    origin: Mutex<Origin>,
    held: Mutex<u32>,
    /// The sensitive books. The server lists them whatever the filter says, as in a search.
    sensitive: Mutex<Vec<RangeInclusive<u32>>>,
    /// A book the server lists twice in a row.
    repeated: Mutex<Option<u32>>,
}

impl FakeServer {
    const fn new() -> Self {
        Self {
            seen: Mutex::new(Vec::new()),
            asks: Mutex::new(Vec::new()),
            slow: Mutex::new(Vec::new()),
            failure: Mutex::new(None),
            origin: Mutex::new(Origin::Server),
            held: Mutex::new(CATALOGUE),
            sensitive: Mutex::new(Vec::new()),
            repeated: Mutex::new(None),
        }
    }

    /// The requests so far, in order.
    pub fn requests(&self) -> Vec<ListQuery> {
        locked(&self.seen).clone()
    }

    /// The pages asked for so far.
    pub fn pages(&self) -> Vec<u32> {
        self.requests().iter().map(|query| query.page).collect()
    }

    /// How far each request went for an answer of the server.
    pub fn asks(&self) -> Vec<Ask> {
        locked(&self.asks).clone()
    }

    /// An answer to a search for `text` takes `by` to come.
    pub fn slow_for(&self, text: &str, delay: Duration) {
        locked(&self.slow).push((text.to_owned(), delay));
    }

    /// The next request for `page` fails with `error`, once.
    pub fn fail_once(&self, page: u32, error: ContentError) {
        *locked(&self.failure) = Some((page, error));
    }

    /// From now on the answers say they came from `origin`.
    pub fn answer_from(&self, origin: Origin) {
        *locked(&self.origin) = origin;
    }

    /// A new book is added to the server: the newest, so the others move down one place.
    pub fn add_book(&self) {
        let mut held = locked(&self.held);
        *held = held.saturating_add(1);
    }

    /// From now on the server holds `count` books.
    pub fn hold(&self, count: u32) {
        *locked(&self.held) = count;
    }

    /// The books `numbers` are sensitive ones.
    pub fn mark_sensitive(&self, numbers: RangeInclusive<u32>) {
        locked(&self.sensitive).push(numbers);
    }

    /// From now on the server lists the book `number` twice in a row.
    pub fn list_twice(&self, number: u32) {
        *locked(&self.repeated) = Some(number);
    }

    /// The book `number`, with a class when it is a sensitive one.
    fn book(&self, number: u32) -> Book {
        let ranges = locked(&self.sensitive);
        let sensitive = ranges.iter().any(|each| each.contains(&number));
        drop(ranges);
        book(number, if sensitive { &["Gore"] } else { &[] })
    }

    fn delay_of(&self, query: &ListQuery) -> Duration {
        let text = query.search.clone().unwrap_or_default();
        let found = locked(&self.slow)
            .iter()
            .find(|(each, _)| *each == text)
            .map(|(_, delay)| *delay);
        found.unwrap_or(Duration::ZERO)
    }

    fn failure_for(&self, page: u32) -> Option<ContentError> {
        let mut failure = locked(&self.failure);
        let due = failure.as_ref().is_some_and(|(wanted, _)| *wanted == page);
        let taken = due.then(|| failure.take()).flatten();
        drop(failure);
        taken.map(|(_, error)| error)
    }

    async fn serve(&self, query: &ListQuery) -> Result<Loaded<BookPage>, ContentError> {
        gatuno_testkit::time::sleep(self.delay_of(query)).await;
        if let Some(error) = self.failure_for(query.page) {
            return Err(error);
        }
        let origin = *locked(&self.origin);
        Ok(Loaded {
            value: self.answer(query, *locked(&self.held)),
            origin,
        })
    }

    fn numbers(&self, held: u32) -> impl Iterator<Item = u32> {
        let twice = *locked(&self.repeated);
        (1..=held).flat_map(move |number| {
            std::iter::once(number).chain(twice.filter(|again| *again == number))
        })
    }

    fn answer(&self, query: &ListQuery, held: u32) -> BookPage {
        let needle = query.search.clone().unwrap_or_default().to_lowercase();
        let mut found: Vec<Book> = self
            .numbers(held)
            .map(|number| self.book(number))
            .filter(|each| each.title.to_lowercase().contains(&needle))
            .collect();
        let reversed = query.order == Order::Desc
            && matches!(query.order_by, OrderBy::Title | OrderBy::CreatedAt);
        if reversed {
            found.reverse();
        }
        let limit = query.effective_limit();
        let total = u32::try_from(found.len()).expect("count");
        let skip =
            usize::try_from(query.page.saturating_sub(1).saturating_mul(limit)).expect("skip");
        let take = usize::try_from(limit).expect("take");
        BookPage {
            books: found.into_iter().skip(skip).take(take).collect(),
            hidden: 0,
            total,
            page: query.page,
            limit,
            total_pages: total.div_ceil(limit).max(1),
        }
    }
}

impl BookRepository for FakeServer {
    fn list<'port>(
        &'port self,
        query: &'port ListQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>> {
        locked(&self.seen).push(query.clone());
        locked(&self.asks).push(ask);
        Box::pin(self.serve(query))
    }

    fn by_ids<'port>(
        &'port self,
        _ids: &'port [BookId],
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<Vec<Book>>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn details<'port>(
        &'port self,
        _book: &'port BookId,
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn saved(&self, _query: &ListQuery) -> Result<Option<BookPage>, CacheError> {
        Ok(None)
    }

    fn cached(&self, _book: &BookId) -> Result<Option<Book>, CacheError> {
        Ok(None)
    }
}

/// The chapters are not read by the list.
#[derive(Debug)]
struct Unused;

impl ChapterRepository for Unused {
    fn list<'port>(
        &'port self,
        _query: &'port gatuno_content::ChapterQuery,
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<gatuno_content::ChapterPage>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn manifest<'port>(
        &'port self,
        _chapter: &'port gatuno_core::ChapterId,
        _: Ask,
    ) -> PortFuture<'port, Result<Loaded<gatuno_content::Manifest>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn fetch_manifest<'port>(
        &'port self,
        _chapter: &'port gatuno_core::ChapterId,
        _receive: Duration,
    ) -> PortFuture<'port, Result<gatuno_content::Manifest, gatuno_content::ManifestFailure>> {
        Box::pin(std::future::ready(Err(
            gatuno_content::ManifestFailure::Offline,
        )))
    }

    fn fetch_many<'port>(
        &'port self,
        _ids: &'port [gatuno_core::ChapterId],
    ) -> PortFuture<'port, Result<Vec<gatuno_content::Chapter>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn cached(
        &self,
        _chapter: &gatuno_core::ChapterId,
    ) -> Result<Option<gatuno_content::Chapter>, CacheError> {
        Ok(None)
    }

    fn cached_of_book(&self, _book: &BookId) -> Result<Vec<gatuno_content::Chapter>, CacheError> {
        Ok(Vec::new())
    }

    fn language(&self, _book: &BookId) -> Result<Option<String>, CacheError> {
        Ok(None)
    }

    fn keep_language(
        &self,
        _scope: &gatuno_core::RequestScope,
        _choice: (&BookId, Option<&str>),
    ) -> Result<(), CacheError> {
        Ok(())
    }

    fn cached_manifest(
        &self,
        _chapter: &gatuno_core::ChapterId,
    ) -> Result<Option<gatuno_content::Manifest>, CacheError> {
        Ok(None)
    }
}

type LabelAnswer = Result<Loaded<Vec<Named>>, ContentError>;

/// Fake tag and author lists: what each answers and after how long.
#[derive(Debug)]
pub struct FakeLabels {
    tags: Mutex<LabelAnswer>,
    authors: Mutex<LabelAnswer>,
    delay: Mutex<Duration>,
    asked: Mutex<Vec<LabelKind>>,
    answered: Mutex<Vec<LabelKind>>,
}

/// The id of the label `number`.
#[must_use]
pub fn label_id(number: u32) -> String {
    format!("0190a2b4-7c1d-7000-8000-{number:012}")
}

/// Labels as `content` answers them: the numbers of the ids and the names.
///
/// # Errors
/// Never; it is the answer of a load that worked.
pub fn labels(origin: Origin, names: &[(u32, &str)]) -> LabelAnswer {
    let list = names.iter().map(|(number, name)| Named {
        identifier: label_id(*number),
        name: (*name).to_owned(),
    });
    Ok(Loaded {
        value: list.collect(),
        origin,
    })
}

impl FakeLabels {
    /// Tags 1 "Action", 2 "Drama" and 3 "Horror"; authors 11 "Otomo" and 12 "Toriyama".
    fn new() -> Self {
        let tags = [(1, "Action"), (2, "Drama"), (3, "Horror")];
        let authors = [(11, "Otomo"), (12, "Toriyama")];
        Self {
            tags: Mutex::new(labels(Origin::Server, &tags)),
            authors: Mutex::new(labels(Origin::Server, &authors)),
            delay: Mutex::new(Duration::ZERO),
            asked: Mutex::new(Vec::new()),
            answered: Mutex::new(Vec::new()),
        }
    }

    /// From now on the list of `kind` answers `answer`.
    pub fn answer(&self, kind: LabelKind, answer: LabelAnswer) {
        let list = match kind {
            LabelKind::Tags => &self.tags,
            LabelKind::Authors => &self.authors,
        };
        *locked(list) = answer;
    }

    /// From now on an answer takes `by` to come. What it says is settled when it is asked for.
    pub fn slow(&self, delay: Duration) {
        *locked(&self.delay) = delay;
    }

    /// The lists asked for so far, in order.
    pub fn asked(&self) -> Vec<LabelKind> {
        locked(&self.asked).clone()
    }

    /// The lists whose request ran to its end.
    pub fn answered(&self) -> Vec<LabelKind> {
        locked(&self.answered).clone()
    }

    fn serve(&self, kind: LabelKind) -> PortFuture<'_, LabelAnswer> {
        locked(&self.asked).push(kind);
        let answer = match kind {
            LabelKind::Tags => locked(&self.tags).clone(),
            LabelKind::Authors => locked(&self.authors).clone(),
        };
        let delay = *locked(&self.delay);
        Box::pin(async move {
            gatuno_testkit::time::sleep(delay).await;
            locked(&self.answered).push(kind);
            answer
        })
    }
}

impl LabelRepository for FakeLabels {
    fn tags(&self) -> PortFuture<'_, LabelAnswer> {
        self.serve(LabelKind::Tags)
    }

    fn authors(&self) -> PortFuture<'_, LabelAnswer> {
        self.serve(LabelKind::Authors)
    }

    fn clear(&self) -> Result<(), CacheError> {
        Ok(())
    }
}

/// The readings of `progress`, and the reads asked for.
#[derive(Debug)]
pub struct Marks {
    /// What a read finds.
    kept: Mutex<HashMap<(UserKey, BookId), Reading>>,
    /// Each read: the user and all the books asked for at once.
    asked: Mutex<Vec<(UserKey, Vec<BookId>)>>,
    /// A read waits for a permit; there are many until a test takes them.
    pub hold: Semaphore,
    saves: watch::Sender<u32>,
    scope: Arc<FakeScope>,
}

impl Marks {
    fn new(scope: Arc<FakeScope>) -> Self {
        Self {
            kept: Mutex::new(HashMap::new()),
            asked: Mutex::new(Vec::new()),
            hold: Semaphore::new(1000),
            saves: watch::Sender::new(0),
            scope,
        }
    }

    /// `user` is at `chapter` of the book `number`.
    ///
    /// # Panics
    /// When `user` is no id, which fails the test.
    pub fn keep(&self, user: &str, (number, chapter): (u32, f64)) {
        let reading = Reading::Chapter {
            number: chapter,
            total: None,
        };
        let who = UserKey::User(UserId::new(user).expect("user"));
        locked(&self.kept).insert((who, book_id(number)), reading);
    }

    /// A save in the reader.
    pub fn save(&self) {
        self.saves
            .send_modify(|count| *count = count.wrapping_add(1));
    }

    /// The reads so far.
    pub fn reads(&self) -> Vec<(UserKey, Vec<BookId>)> {
        locked(&self.asked).clone()
    }

    fn note_read(&self, who: &UserKey, books: &[BookId]) {
        locked(&self.asked).push((who.clone(), books.to_vec()));
    }

    fn find(&self, who: &UserKey, books: Vec<BookId>) -> HashMap<BookId, Reading> {
        let kept = locked(&self.kept);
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
struct Saved(watch::Receiver<u32>);

impl Watching<()> for Saved {
    fn changed(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(next_save(&mut self.0))
    }
}

async fn next_save(saves: &mut watch::Receiver<u32>) -> Option<()> {
    saves.changed().await.ok()
}

#[derive(Debug)]
struct Shelf(Arc<Marks>);

impl Positions for Shelf {
    fn user(&self) -> UserKey {
        UserKey::of(self.0.scope.value.borrow().user_id())
    }

    fn readings<'port>(
        &'port self,
        who: &'port UserKey,
        books: Vec<BookId>,
    ) -> PortFuture<'port, Option<HashMap<BookId, Reading>>> {
        Box::pin(read_held(&self.0, who, books))
    }

    fn watch(&self) -> Watcher<()> {
        Box::new(Saved(self.0.saves.subscribe()))
    }
}

/// The scope of a session the test moves: a sign-out or a change of user is [`Self::move_to`].
#[derive(Debug)]
pub struct FakeScope {
    value: watch::Sender<RequestScope>,
    told: Told,
}

/// Whether the watchers of a [`FakeScope`] tell its changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Told {
    /// As the real one does.
    Changes,
    /// Never, so what the screen does is what the check of the answer does.
    Nothing,
}

impl FakeScope {
    fn new(told: Told) -> Self {
        Self {
            value: watch::Sender::new(scope(1, Some(USER_A))),
            told,
        }
    }

    /// The session ends or another user signs in.
    pub fn move_to(&self, generation: u64, user: Option<&str>) {
        self.value.send_replace(scope(generation, user));
    }
}

/// A user id.
pub const USER_A: &str = "5f1c1c52-0000-4000-8000-0000000000a1";
/// Another user id.
pub const USER_B: &str = "5f1c1c52-0000-4000-8000-0000000000b1";

fn scope(generation: u64, user: Option<&str>) -> RequestScope {
    let user = user.map(|text| UserId::new(text).expect("user"));
    RequestScope::new(Generation::new(generation), user)
}

#[derive(Debug)]
struct ScopeChanges(watch::Receiver<RequestScope>);

impl Watching<Option<UserId>> for ScopeChanges {
    fn changed(&mut self) -> PortFuture<'_, Option<Option<UserId>>> {
        Box::pin(async {
            self.0.changed().await.ok()?;
            Some(self.0.borrow_and_update().user_id().cloned())
        })
    }
}

#[derive(Debug)]
struct Silence;

impl Watching<Option<UserId>> for Silence {
    fn changed(&mut self) -> PortFuture<'_, Option<Option<UserId>>> {
        Box::pin(std::future::pending())
    }
}

impl Scope for FakeScope {
    fn current(&self) -> RequestScope {
        self.value.borrow().clone()
    }

    fn watch(&self) -> Watcher<Option<UserId>> {
        match self.told {
            Told::Changes => Box::new(ScopeChanges(self.value.subscribe())),
            Told::Nothing => Box::new(Silence),
        }
    }
}

/// The reachability of the server, which the test turns. It has no say in what the server answers.
#[derive(Debug)]
pub struct FakeReach {
    value: watch::Sender<Reach>,
    /// Whether a check of the server runs.
    checking: watch::Sender<bool>,
}

impl FakeReach {
    /// A server that answers.
    fn new() -> Self {
        Self {
            value: watch::Sender::new(Reach::Reachable),
            checking: watch::Sender::new(false),
        }
    }

    /// The value changes, which ends a check that runs.
    pub fn turn(&self, reach: Reach) {
        self.value.send_replace(reach);
        self.checking.send_replace(false);
    }

    /// A check of the server starts. It ends with [`Self::turn`].
    pub fn check(&self) {
        self.checking.send_replace(true);
    }

    async fn checked(&self) -> Reach {
        let mut checking = self.checking.subscribe();
        checking.wait_for(|runs| !runs).await.expect("alive");
        *self.value.borrow()
    }
}

#[derive(Debug)]
struct ReachChanges(watch::Receiver<Reach>);

impl Watching<Reach> for ReachChanges {
    fn changed(&mut self) -> PortFuture<'_, Option<Reach>> {
        Box::pin(async {
            self.0.changed().await.ok()?;
            Some(*self.0.borrow_and_update())
        })
    }
}

impl ServerReach for FakeReach {
    fn current(&self) -> Reach {
        *self.value.borrow()
    }

    fn watch(&self) -> Watcher<Reach> {
        Box::new(ReachChanges(self.value.subscribe()))
    }

    fn settled(&self) -> PortFuture<'_, Reach> {
        Box::pin(self.checked())
    }
}

/// One screen and what it runs over.
#[derive(Debug)]
pub struct Harness {
    /// The screen under test.
    pub screen: Screen,
    /// What answers behind `content`.
    pub server: Arc<FakeServer>,
    /// The tag and author lists behind `content`.
    pub labels: Arc<FakeLabels>,
    /// The scope of the session.
    pub scope: Arc<FakeScope>,
    /// The readings of the cards.
    pub marks: Arc<Marks>,
    /// Whether the server answers, as `http` says.
    pub reach: Arc<FakeReach>,
    /// The settings `content` follows.
    pub settings: Arc<Settings>,
    ports: Ports,
}

impl Harness {
    /// Another screen over the same parts.
    #[must_use]
    pub fn another(&self) -> Screen {
        Screen::open(self.ports.clone(), &Handle::current(), Opening::default())
    }
}

/// Settings that show sensitive content.
///
/// # Panics
/// When they cannot be built, which fails the test.
#[must_use]
pub fn settings() -> Arc<Settings> {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("settings.json");
    // Kept so the path stays valid for the whole test.
    let _kept = dir.keep();
    let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    settings
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("value");
    Arc::new(settings)
}

/// The real content object over the fake server and the settings.
fn content_over(
    server: &Arc<FakeServer>,
    lists: &Arc<FakeLabels>,
    settings: &Arc<Settings>,
) -> Content {
    let books: Arc<dyn BookRepository> = server.clone();
    let labels: Arc<dyn LabelRepository> = lists.clone();
    let repositories = Repositories {
        books,
        chapters: Arc::new(Unused),
        labels,
    };
    Content::new(repositories, Arc::clone(settings))
}

/// Opens a screen on `query`, over the real content object, and lets its first load run.
#[must_use]
pub fn open_on(query: Query) -> Harness {
    open_told(query, Told::Changes)
}

/// As [`open_on`], with a scope whose watchers tell what `told` says.
#[must_use]
pub fn open_told(query: Query, told: Told) -> Harness {
    let opening = Opening {
        query,
        ..Opening::default()
    };
    open_with(opening, told)
}

/// Opens a screen on `opening`.
///
/// # Panics
/// When the store cannot be built, which fails the test.
#[must_use]
pub fn open_with(opening: Opening, told: Told) -> Harness {
    let store = Arc::new(in_memory_store(&[Browse::set()]).expect("store"));
    open_stored(opening, told, Arc::new(StoredLayout::new(store)))
}

/// As [`open_with`], with the layout choice in `layout`.
#[must_use]
pub fn open_stored(opening: Opening, told: Told, layout: Arc<dyn LayoutStore>) -> Harness {
    let server = Arc::new(FakeServer::new());
    let settings = settings();
    let labels = Arc::new(FakeLabels::new());
    let content = Arc::new(content_over(&server, &labels, &settings));
    let scope = Arc::new(FakeScope::new(told));
    let reach = Arc::new(FakeReach::new());
    let (marks, positions) = kept_for(&scope);
    let ports = Ports {
        positions,
        books: Arc::new(ContentBooks::new(Arc::clone(&content))),
        labels: Arc::new(ContentLabels::new(content)),
        layouts: Arc::new(Layouts::new(layout, Handle::current())),
        scope: fake_scope(&scope),
        server: fake_reach(&reach),
    };
    Harness {
        screen: Screen::open(ports.clone(), &Handle::current(), opening),
        server,
        labels,
        scope,
        marks,
        reach,
        settings,
        ports,
    }
}

fn kept_for(scope: &Arc<FakeScope>) -> (Arc<Marks>, Arc<dyn Positions>) {
    let marks = Arc::new(Marks::new(Arc::clone(scope)));
    let shelf = Shelf(Arc::clone(&marks));
    (marks, Arc::new(shelf))
}

fn fake_scope(scope: &Arc<FakeScope>) -> Arc<dyn Scope> {
    scope.clone()
}

fn fake_reach(reach: &Arc<FakeReach>) -> Arc<dyn ServerReach> {
    reach.clone()
}

/// Opens a screen on the default query.
pub async fn open() -> Harness {
    let harness = open_on(Query::default());
    idle().await;
    harness
}

/// Lets every task that can run, run, without moving the clock.
pub async fn idle() {
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
}

/// Moves the clock by `span` and lets what that wakes run.
pub async fn pass(span: Duration) {
    // First let the tasks start their timers, or they would count from after the move.
    idle().await;
    advance(span).await;
    idle().await;
}

/// Lets the debounce pass. The timers of the runtime round up to the millisecond, so the exact
/// duration can fall just short.
pub async fn debounced() {
    pass(gatuno_browse::domain::DEBOUNCE.saturating_add(Duration::from_millis(5))).await;
}

/// Runs a test body on the paused runner.
///
/// # Panics
/// When the runtime cannot be built, which fails the test.
pub fn run<F: Future>(body: F) -> F::Output {
    block_on_paused(body).expect("runtime")
}

/// The titles of the books of a state.
#[must_use]
pub fn titles(state: &State) -> Vec<String> {
    state.books.iter().map(|each| each.title.clone()).collect()
}

/// The load of the state now.
#[must_use]
pub fn load(harness: &Harness) -> Load {
    harness.screen.state().load
}

/// The filter sheet of the state now.
///
/// # Panics
/// When it is closed, which fails the test.
#[must_use]
pub fn sheet(harness: &Harness) -> Sheet {
    harness.screen.state().sheet.expect("the sheet is open")
}
