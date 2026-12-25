//! What the tests share: the screen over the real content object, on a fake book repository.

use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_browse::adapters::ContentBooks;
use gatuno_browse::application::{Ports, Screen};
use gatuno_browse::domain::{Load, Query, Scope, State, Watcher, Watching};
use gatuno_content::domain::PortFuture;
use gatuno_content::{
    Book, BookPage, BookRepository, CacheError, ChapterRepository, Content, ContentError,
    LabelRepository, ListQuery, Loaded, Order, OrderBy, Origin, Repositories, SensitiveContent,
};
use gatuno_core::{BookId, Generation, RequestScope, UserId};
use gatuno_preferences::Settings;
use gatuno_testkit::time::advance;
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use tokio::runtime::Handle;
use tokio::sync::watch;

/// How many books the fake server holds, titled "Book 01" and on.
pub const CATALOGUE: u32 = 45;

fn locked<T>(value: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The book `number` of the catalogue.
fn book(number: u32) -> Book {
    Book {
        book_id: BookId::new(&format!("123e4567-e89b-12d3-a456-{number:012}")).expect("id"),
        title: format!("Book {number:02}"),
        description: None,
        cover: None,
        cover_metadata: None,
        book_type: None,
        publication: Some(2000_u32.saturating_add(number)),
        total_chapters: Some(number),
        created_at: None,
        updated_at: None,
        relations: None,
    }
}

/// A fake server: books 1 to [`CATALOGUE`], added in that order.
#[derive(Debug)]
pub struct FakeServer {
    seen: Mutex<Vec<ListQuery>>,
    slow: Mutex<Vec<(String, Duration)>>,
    failure: Mutex<Option<(u32, ContentError)>>,
    origin: Mutex<Origin>,
    held: Mutex<u32>,
}

impl FakeServer {
    const fn new() -> Self {
        Self {
            seen: Mutex::new(Vec::new()),
            slow: Mutex::new(Vec::new()),
            failure: Mutex::new(None),
            origin: Mutex::new(Origin::Server),
            held: Mutex::new(CATALOGUE),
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
            value: Self::answer(query, *locked(&self.held)),
            origin,
        })
    }

    fn answer(query: &ListQuery, held: u32) -> BookPage {
        let needle = query.search.clone().unwrap_or_default().to_lowercase();
        let mut found: Vec<Book> = (1..=held)
            .map(book)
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
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>> {
        locked(&self.seen).push(query.clone());
        Box::pin(self.serve(query))
    }

    fn details<'port>(
        &'port self,
        _book: &'port BookId,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn cached(&self, _book: &BookId) -> Result<Option<Book>, CacheError> {
        Ok(None)
    }
}

/// The chapters and the labels are not read by the list.
#[derive(Debug)]
struct Unused;

impl ChapterRepository for Unused {
    fn list<'port>(
        &'port self,
        _query: &'port gatuno_content::ChapterQuery,
    ) -> PortFuture<'port, Result<Loaded<gatuno_content::ChapterPage>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn manifest<'port>(
        &'port self,
        _chapter: &'port gatuno_core::ChapterId,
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

    fn cached(
        &self,
        _chapter: &gatuno_core::ChapterId,
    ) -> Result<Option<gatuno_content::Chapter>, CacheError> {
        Ok(None)
    }

    fn cached_of_book(&self, _book: &BookId) -> Result<Vec<gatuno_content::Chapter>, CacheError> {
        Ok(Vec::new())
    }

    fn cached_manifest(
        &self,
        _chapter: &gatuno_core::ChapterId,
    ) -> Result<Option<gatuno_content::Manifest>, CacheError> {
        Ok(None)
    }
}

impl LabelRepository for Unused {
    fn tags(&self) -> PortFuture<'_, Result<Loaded<Vec<gatuno_content::Named>>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn authors(&self) -> PortFuture<'_, Result<Loaded<Vec<gatuno_content::Named>>, ContentError>> {
        Box::pin(std::future::ready(Err(ContentError::Offline)))
    }

    fn clear(&self) -> Result<(), CacheError> {
        Ok(())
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

/// One screen and what it runs over.
#[derive(Debug)]
pub struct Harness {
    /// The screen under test.
    pub screen: Screen,
    /// What answers behind `content`.
    pub server: Arc<FakeServer>,
    /// The scope of the session.
    pub scope: Arc<FakeScope>,
    /// The settings `content` follows.
    pub settings: Arc<Settings>,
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
fn content_over(server: &Arc<FakeServer>, settings: &Arc<Settings>) -> Content {
    let unused = Arc::new(Unused);
    let books: Arc<dyn BookRepository> = server.clone();
    let chapters: Arc<dyn ChapterRepository> = unused.clone();
    let repositories = Repositories {
        books,
        chapters,
        labels: unused,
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
    let server = Arc::new(FakeServer::new());
    let settings = settings();
    let content = content_over(&server, &settings);
    let scope = Arc::new(FakeScope::new(told));
    let fake_scope: Arc<dyn Scope> = scope.clone();
    let ports = Ports {
        books: Arc::new(ContentBooks::new(Arc::new(content))),
        scope: fake_scope,
    };
    let screen = Screen::open(ports, &Handle::current(), query);
    Harness {
        screen,
        server,
        scope,
        settings,
    }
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
