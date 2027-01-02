//! A device with a signed-in user or a guest: the real reads of `content` on a mock server, and
//! the progress object over the same store and session.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gatuno_content::{
    Book, BookRepository, ChapterKind, ChapterQuery, ChapterRepository, Content, ListQuery,
    ServerBooks, ServerChapters, ServerRead,
};
use gatuno_core::{Ask, BookId, ChapterId, ServerAddress, UserId};
use gatuno_http::{Config, Http};
use gatuno_progress::{BookPosition, ChapterRef, HttpSync, Progress, Save, Target, UserKey};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::rusqlite::trace::{TraceEvent, TraceEventCodes};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{
    FakeSecretStore, HttpMock, block_on, in_memory_store, recorded_first, recorded_with,
};
use serde_json::{Value, json};

/// Access tokens that name two users and expire far ahead.
pub const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
/// The token of the second user.
pub const BRUNO: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const ANA_ID: &str = "123e4567-e89b-12d3-a456-426614174000";

static STATEMENTS: AtomicUsize = AtomicUsize::new(0);

/// The id of a book of the fixtures.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn book(number: u32) -> BookId {
    BookId::new(&format!("123e4567-e89b-12d3-a456-4266141741{number:02}")).expect("id")
}

/// The id of a chapter of the fixtures.
///
/// # Panics
/// Never: the text is a UUID.
#[must_use]
pub fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("123e4567-e89b-12d3-a456-4266141742{number:02}")).expect("id")
}

/// The key of a token's user.
///
/// # Panics
/// Never: the ids are constants.
#[must_use]
pub fn key(token: &str) -> UserKey {
    let account = if token == ANA {
        ANA_ID
    } else {
        "223e4567-e89b-12d3-a456-426614174000"
    };
    UserKey::User(UserId::new(account).expect("id"))
}

/// `readingProgress` of a list item: the count, and the last chapter as (fixture number, number,
/// language).
#[must_use]
pub fn server_reading(read: u32, last: Option<(u32, f64, &str)>) -> Value {
    let last = last.map(|(fixture, index, language)| {
        json!({"id": chapter(fixture).as_str(), "title": "Chapter", "index": index,
               "languageCode": language})
    });
    json!({"chaptersRead": read, "lastChapter": last})
}

/// The chapters per language of a book, as (language, count).
pub type Counts<'data> = Option<&'data [(&'data str, u32)]>;

fn per_language(counts: Counts<'_>) -> Value {
    counts.map_or(Value::Null, |each| {
        let one = |(language, count): &(&str, u32)| json!({"language": language, "count": count});
        Value::Array(each.iter().map(one).collect())
    })
}

/// A list item as a signed-in reader gets it: the recorded one with other values.
///
/// # Panics
/// When the recorded answer has no such field.
#[must_use]
pub fn user_item((number, total): (u32, u32), counts: Counts<'_>, reading: &Value) -> Value {
    let changes = json!({"id": book(number).as_str(), "totalChapters": total,
        "chaptersPerLanguage": per_language(counts), "readingProgress": reading});
    recorded_first("books-user", &changes).expect("recorded")
}

/// A list item as a guest gets it, with no `readingProgress`.
///
/// # Panics
/// When the recorded answer has no such field.
#[must_use]
pub fn guest_item(number: u32, total: u32) -> Value {
    let changes = json!({"id": book(number).as_str(), "totalChapters": total});
    recorded_first("books", &changes).expect("recorded")
}

/// A chapter of a chapter list.
#[derive(Debug, Clone, Copy)]
pub struct Listed {
    fixture: u32,
    index: f64,
    language: &'static str,
    mark: ServerRead,
}

impl Listed {
    /// A chapter the user has not read on the server.
    #[must_use]
    pub const fn new(fixture: u32, index: f64, language: &'static str) -> Self {
        Self {
            fixture,
            index,
            language,
            mark: ServerRead::Unread,
        }
    }

    /// Marked read on the server.
    #[must_use]
    pub const fn read(self) -> Self {
        Self {
            mark: ServerRead::Read,
            ..self
        }
    }
}

/// The store and the session of one device, and the server it talks to.
#[derive(Debug)]
pub struct Device {
    api: HttpMock,
    database: Arc<Database>,
    session: Arc<Session>,
    /// The progress object over the store and the session.
    pub progress: Progress,
}

impl Device {
    /// A device nobody signed in on.
    ///
    /// # Panics
    /// When a fixture cannot be set up.
    pub async fn guest() -> Self {
        let api = HttpMock::start().await;
        let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
        let secrets = Arc::new(FakeSecretStore::new());
        let origin = address.origin().clone();
        let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
        let session = Arc::new(session.expect("session"));
        let sets = [Content::set(), Progress::set()];
        let database = Arc::new(in_memory_store(&sets).expect("store"));
        let progress = Progress::build(Arc::clone(&database), Arc::clone(&session));
        Self {
            api,
            database,
            session,
            progress,
        }
    }

    /// A device the user of `token` signed in on.
    pub async fn of(token: &str) -> Self {
        let device = Self::guest().await;
        device.sign_in(token);
        device
    }

    /// # Panics
    /// When the session refuses the sign-in.
    pub fn sign_in(&self, token: &str) {
        let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
        let (access, refresh) = (Token::new(token), Token::new("refresh"));
        let held = Credentials::new(address.origin().clone(), access, refresh);
        self.session.store_sign_in(held).expect("sign in");
    }

    /// # Panics
    /// When the session cannot be cleared.
    pub fn sign_out(&self) {
        self.session.detach().cleared().expect("cleared");
    }

    fn http(&self, server: &str) -> Arc<Http> {
        let address = ServerAddress::new(server).expect("address");
        let config = Config::new(Arc::clone(&self.session), Some(address), "device-1");
        Arc::new(Http::build(config).expect("client"))
    }

    /// The books of the mock.
    #[must_use]
    pub fn repository(&self) -> ServerBooks {
        self.books_at(&self.api.uri())
    }

    fn books_at(&self, server: &str) -> ServerBooks {
        ServerBooks::new(
            self.http(server),
            Arc::clone(&self.database),
            Arc::clone(&self.session),
        )
    }

    async fn answers(&self, route: &str, body: &Value) {
        self.api.reset().await.expect("reset");
        let alive = Mock::given(method("GET")).and(path("/health/liveness"));
        let answer = ResponseTemplate::new(200);
        alive.respond_with(answer).mount(self.api.server()).await;
        let mock = Mock::given(method("GET")).and(path(route));
        let answer = ResponseTemplate::new(200).set_body_json(body);
        mock.respond_with(answer).mount(self.api.server()).await;
    }

    /// The mock the device talks to.
    #[must_use]
    pub const fn server(&self) -> &HttpMock {
        &self.api
    }

    /// A run of the sync against the mock.
    ///
    /// # Panics
    /// When the run fails.
    pub async fn syncs(&self) {
        let sync = HttpSync::new(self.http(&self.api.uri()));
        self.progress.begin().sync(&sync).await.expect("sync");
    }

    /// `GET /books` answers `items`, and the device reads it.
    ///
    /// # Panics
    /// When the read fails.
    pub async fn lists(&self, items: &[Value]) {
        let metadata = json!({"total": items.len(), "page": 1, "lastPage": 1});
        let changes = json!({"data": items, "metadata": metadata});
        let page = recorded_with("books", &changes).expect("recorded");
        self.answers("/books", &page).await;
        let query = ListQuery::default();
        let listed = self.repository().list(&query, Ask::Saved).await;
        assert_eq!(listed.expect("list").value.books.len(), items.len());
    }

    /// The list while the server cannot be reached.
    ///
    /// # Panics
    /// When nothing was saved.
    pub async fn saved_list(&self) -> Vec<Book> {
        let refused = gatuno_testkit::RefusedPort::bind().expect("port");
        let books = self.books_at(&refused.uri());
        let listed = books.list(&ListQuery::default(), Ask::Saved).await;
        listed.expect("saved").value.books
    }

    /// `GET /books/:id` answers the book, and the device reads it.
    ///
    /// # Panics
    /// When the read fails.
    pub async fn details(&self, number: u32, total: u32) {
        let wanted = book(number);
        let changes = json!({"id": wanted.as_str(), "totalChapters": total});
        let body = recorded_with("book", &changes).expect("recorded");
        self.answers(&format!("/books/{}", wanted.as_str()), &body)
            .await;
        let read = self.repository().details(&wanted, Ask::Saved).await;
        read.expect("details");
    }

    fn reader(&self) -> Reader {
        let user = self.session.scope().user_id().map(|_| Reader::User);
        user.unwrap_or(Reader::Guest)
    }

    /// The chapter list of the book answers `chapters`, and the device reads it.
    ///
    /// # Panics
    /// When the read fails.
    pub async fn chapters(&self, number: u32, chapters: &[Listed]) {
        let reader = self.reader();
        let items: Vec<Value> = chapters.iter().map(|each| item(*each, reader)).collect();
        let changes = json!({"data": items, "nextCursor": null, "hasNextPage": false});
        let body = recorded_with(reader.listing(), &changes).expect("recorded");
        let wanted = book(number);
        self.answers(&format!("/books/{}/chapters", wanted.as_str()), &body)
            .await;
        let repository = ServerChapters::new(
            self.http(&self.api.uri()),
            Arc::clone(&self.database),
            Arc::clone(&self.session),
        );
        let query = ChapterQuery::new(wanted);
        let listed = repository.list(&query, Ask::Saved).await;
        assert_eq!(
            listed.expect("chapters").value.chapters.len(),
            chapters.len()
        );
    }

    /// The reader saves the second page of a ten-page chapter.
    ///
    /// # Panics
    /// When the store fails.
    pub fn save(&self, number: u32, chapter_number: u32) {
        let target = Target {
            book: book(number),
            chapter: chapter(chapter_number),
            kind: ChapterKind::Image,
            total_pages: Some(10),
        };
        let save = Save {
            target,
            page: 1,
            furthest: 1,
        };
        let scope = self.progress.scope();
        self.progress.save(&scope, &save).expect("save");
    }

    /// # Panics
    /// When the store fails.
    pub fn mark(&self, number: u32, chapter_number: u32) {
        let mark = ChapterRef {
            book: book(number),
            chapter: chapter(chapter_number),
        };
        let scope = self.progress.scope();
        self.progress.mark_read(&scope, &mark).expect("mark");
    }

    fn execute(&self, sql: &str, values: &[&str]) {
        let connection = self.database.connection();
        let done = connection.execute(sql, gatuno_store::rusqlite::params_from_iter(values));
        drop(connection);
        done.expect("sql");
    }

    /// The server takes every row and mark that waits, as the sync writes it (#487).
    pub fn sent(&self) {
        self.execute("UPDATE progress_entries SET sync_state = 'synced'", &[]);
        self.execute("UPDATE progress_read_marks SET sync_state = 'synced'", &[]);
    }

    /// The server takes the row of one chapter.
    pub fn sent_chapter(&self, number: u32) {
        let sql = "UPDATE progress_entries SET sync_state = 'synced' WHERE chapter_id = ?1";
        self.execute(sql, &[chapter(number).as_str()]);
    }

    /// The positions of `books` for `user`.
    ///
    /// # Panics
    /// When the store fails.
    #[must_use]
    pub fn positions_of(&self, user: &UserKey, books: &[u32]) -> HashMap<BookId, BookPosition> {
        let ids: Vec<BookId> = books.iter().map(|each| book(*each)).collect();
        self.progress.positions(user, &ids).expect("positions")
    }

    /// The positions for the user of the session.
    #[must_use]
    pub fn positions(&self, books: &[u32]) -> HashMap<BookId, BookPosition> {
        self.positions_of(self.progress.scope().user(), books)
    }

    /// The position in one book.
    #[must_use]
    pub fn position(&self, number: u32) -> Option<BookPosition> {
        self.positions(&[number]).remove(&book(number))
    }

    /// The positions, and how many statements the store ran for them. One test only may call
    /// it: the count is of the process.
    #[must_use]
    pub fn traced(&self, books: &[u32]) -> (HashMap<BookId, BookPosition>, usize) {
        STATEMENTS.store(0, Ordering::SeqCst);
        self.trace(Some(counting));
        let found = self.positions(books);
        self.trace(None);
        (found, STATEMENTS.load(Ordering::SeqCst))
    }

    fn trace(&self, with: Option<fn(TraceEvent<'_>)>) {
        let mut connection = self.database.connection();
        let set = connection.trace_v2(TraceEventCodes::SQLITE_TRACE_STMT, with);
        drop(connection);
        set.expect("trace");
    }
}

fn counting(_: TraceEvent<'_>) {
    STATEMENTS.fetch_add(1, Ordering::SeqCst);
}

/// Who a chapter list is answered to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    Guest,
    User,
}

impl Reader {
    /// The recorded chapter list of a guest, or of a user, whose items have `read`.
    const fn listing(self) -> &'static str {
        match self {
            Self::Guest => "chapters",
            Self::User => "chapters-read",
        }
    }
}

fn item(listed: Listed, reader: Reader) -> Value {
    let mut changes = json!({"id": chapter(listed.fixture).as_str(), "index": listed.index,
        "languageCode": listed.language});
    if reader == Reader::User {
        changes["read"] = json!(listed.mark == ServerRead::Read);
    }
    recorded_first(reader.listing(), &changes).expect("recorded")
}

/// Runs a scenario on a runtime.
///
/// # Panics
/// When the runtime cannot be built.
pub fn run(scenario: impl Future<Output = ()>) {
    block_on(scenario).expect("runtime");
}
