//! The real session and client over a mock of `POST /sync`, with answers made from the recorded
//! one.

use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_content::Content;
use gatuno_core::{ChapterId, ServerAddress, UserId};
use gatuno_http::{Config, Http};
use gatuno_progress::{
    BatchAnswer, ChapterProgress, HttpSync, MarkOutcome, Progress, PullAnswer, PushAnswer, Scope,
    SyncError, SyncFuture, SyncServer,
};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::rusqlite::{self, Row};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, in_memory_store, recorded};
use serde_json::{Value, json};

use super::common::{ADA, BOB, book, chapter, image, user};

/// A stamp of the server, `second` seconds into a minute.
#[must_use]
pub fn stamp_at(second: u32) -> String {
    format!("2026-02-03T04:05:{second:02}.000Z")
}

/// A row of the server for the chapter of book 1, from the recorded one.
///
/// # Panics
/// When there is no recorded answer.
#[must_use]
pub fn row(number: u32, (page, total): (u32, u32), second: u32) -> Value {
    let body = recorded("sync-run").expect("recorded");
    let mut row = body["readingProgress"]["synced"][0].clone();
    row["chapterId"] = json!(chapter(number).as_str());
    row["bookId"] = json!(book(1).as_str());
    row["pageIndex"] = json!(page);
    row["totalPages"] = json!(total);
    row["updatedAt"] = json!(stamp_at(second));
    row
}

/// `row` with one field changed; the field is one the api sends.
///
/// # Panics
/// For a field the recorded row does not have.
#[must_use]
pub fn with(mut row: Value, field: &str, value: Value) -> Value {
    assert!(row.get(field).is_some(), "the api sends no {field}");
    row[field] = value;
    row
}

/// The row of a deleted chapter.
#[must_use]
pub fn gone(number: u32, second: u32) -> Value {
    with(row(number, (4, 10), second), "deleted", json!(true))
}

/// The recorded answer with these rows and this cursor.
///
/// # Panics
/// When there is no recorded answer.
#[must_use]
pub fn answer(rows: &[Value], cursor: Option<u32>) -> Value {
    let mut body = recorded("sync-run").expect("recorded");
    body["readingProgress"]["synced"] = json!(rows);
    body["readingProgress"]["cursor"] = json!(cursor.map(stamp_at));
    body
}

/// The app of a test: Ada signed in, over a mock server.
#[derive(Debug)]
pub struct World {
    /// The server.
    pub server: HttpMock,
    /// The session.
    pub session: Arc<Session>,
    /// The store.
    pub database: Arc<Database>,
    /// The object under test.
    pub progress: Progress,
    /// The server's half of the sync, with no pause between single marks.
    pub sync: HttpSync,
    /// The same as the app has it.
    pub paced: HttpSync,
    address: ServerAddress,
}

impl World {
    /// # Panics
    /// When a part cannot be built.
    pub async fn start() -> Self {
        let server = HttpMock::start().await;
        let address = ServerAddress::new(&server.uri()).expect("address");
        let auth = TestAuth::SignedIn {
            user_id: UserId::new(ADA).expect("id"),
            roles: Vec::new(),
            expires_at: u64::MAX,
        };
        let secrets = Arc::new(FakeSecretStore::new());
        let session = Session::with_auth_state(secrets, address.origin().clone(), &auth);
        let session = Arc::new(session.expect("session"));
        let config = Config::new(Arc::clone(&session), Some(address.clone()), "device-1");
        let http = Arc::new(Http::build(config).expect("client"));
        let database =
            Arc::new(in_memory_store(&[Content::set(), Progress::set()]).expect("store"));
        Self {
            progress: Progress::build(Arc::clone(&database), Arc::clone(&session)),
            sync: HttpSync::new(Arc::clone(&http)).paced(Duration::ZERO),
            paced: HttpSync::new(http),
            server,
            session,
            database,
            address,
        }
    }

    /// Answers the next pulls with `reply`, and forgets the requests before.
    ///
    /// # Panics
    /// When the mock cannot be reset.
    pub async fn replies(&self, reply: ResponseTemplate) {
        self.server.reset().await.expect("reset");
        let stub = Mock::given(method("POST")).and(path("/sync"));
        stub.respond_with(reply).mount(self.server.server()).await;
    }

    /// Answers the next pulls with these rows and this cursor.
    pub async fn answers(&self, rows: &[Value], cursor: Option<u32>) {
        let body = answer(rows, cursor);
        self.replies(ResponseTemplate::new(201).set_body_json(body))
            .await;
    }

    /// As [`World::answers`], after `delay`.
    pub async fn held(&self, (rows, cursor): (&[Value], u32), delay: Duration) {
        let reply = ResponseTemplate::new(201).set_body_json(answer(rows, Some(cursor)));
        self.replies(reply.set_delay(delay)).await;
    }

    /// # Errors
    /// Those of the pull.
    pub async fn pull(&self) -> Result<(), SyncError> {
        self.progress.begin().pull(&self.sync).await
    }

    /// Pulls an answer, which has to be taken.
    ///
    /// # Panics
    /// When the pull fails.
    pub async fn pulled(&self, rows: &[Value], cursor: Option<u32>) {
        self.answers(rows, cursor).await;
        self.pull().await.expect("pull");
    }

    /// The bodies of the requests since the last answer was set.
    ///
    /// # Panics
    /// When the mock records none or a body is not JSON.
    pub async fn sent(&self) -> Vec<Value> {
        let requests = self.server.server().received_requests().await;
        let requests = requests.expect("recording");
        // The pulls only: the client also asks for the health of the server when it likes.
        requests
            .iter()
            .filter(|each| each.url.path() == "/sync")
            .map(|each| serde_json::from_slice(&each.body).expect("json"))
            .collect()
    }

    /// The chapter Ada's position in book 1 says she reached.
    ///
    /// # Panics
    /// When the store fails.
    #[must_use]
    pub fn reached(&self) -> Option<ChapterId> {
        let books = [book(1)];
        let found = self.progress.positions(&user(ADA), &books).expect("store");
        let position = found.get(&books[0])?;
        position.chapter.as_ref().map(|each| each.chapter.clone())
    }

    /// What Ada reads of a chapter.
    ///
    /// # Panics
    /// When the store fails.
    #[must_use]
    pub fn kept(&self, number: u32) -> Option<ChapterProgress> {
        let found = self.progress.progress(&user(ADA), &chapter(number));
        found.expect("store")
    }

    /// Ada saves a page of a ten-page chapter.
    ///
    /// # Panics
    /// When the save fails.
    #[must_use]
    pub fn save(&self, number: u32, page: u32) -> ChapterProgress {
        let scope = self.progress.scope();
        let saved = self.progress.save(&scope, &image((number, 10, page)));
        saved.expect("save")
    }

    /// Signs Ada out (step 2 of the sign-out sequence).
    pub fn sign_out(&self) {
        drop(self.session.detach());
    }

    /// # Panics
    /// When the tokens are not stored.
    pub fn sign_in(&self, account: &str) {
        let payload = json!({ "sub": account, "roles": [], "exp": u64::MAX });
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let header = part(&json!({ "alg": "none" }));
        let access = Token::new(format!("{header}.{}.sig", part(&payload)));
        let refresh = Token::new("refresh");
        let credentials = Credentials::new(self.address.origin().clone(), access, refresh);
        self.session.store_sign_in(credentials).expect("sign in");
    }

    /// Signs Ada out and Bob in.
    pub fn switch_to_bob(&self) {
        self.sign_out();
        self.sign_in(BOB);
    }

    /// The guest saves a page of a ten-page chapter and marks it read.
    ///
    /// # Panics
    /// When a write fails.
    pub fn as_guest(&self, work: impl FnOnce(&Progress, &Scope)) {
        self.sign_out();
        work(&self.progress, &self.progress.scope());
        self.sign_in(ADA);
    }

    /// The stored cursor of Ada, as the next request sends it.
    ///
    /// # Panics
    /// When the pull that asks fails.
    pub async fn cursor_sent(&self) -> Value {
        self.answers(&[], None).await;
        self.pull().await.expect("pull");
        self.sent().await[0]["lastSyncAt"].clone()
    }

    /// The rows stored under a key, as `(chapter, page, sync_state)`.
    ///
    /// # Panics
    /// When the store fails.
    #[must_use]
    pub fn stored(&self, key: &str) -> Vec<(String, u32, String)> {
        let connection = self.database.connection();
        let sql = "SELECT chapter_id, page, sync_state FROM progress_entries \
                   WHERE user_key = ?1 ORDER BY chapter_id";
        let mut statement = connection.prepare(sql).expect("sql");
        let rows = statement.query_map([key], stored_row).expect("query");
        let found = rows.map(|each| each.expect("row")).collect();
        drop(statement);
        drop(connection);
        found
    }
}

fn stored_row(row: &Row<'_>) -> rusqlite::Result<(String, u32, String)> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

/// A server that does something before it gives its answer, where a response delayed by the
/// mock could not: after the client took it and before it is stored.
pub struct Meanwhile<'test> {
    /// What it answers.
    pub answer: PullAnswer,
    /// What happens first.
    pub then: Box<dyn Fn() + Send + Sync + 'test>,
}

impl std::fmt::Debug for Meanwhile<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Meanwhile").finish_non_exhaustive()
    }
}

impl SyncServer for Meanwhile<'_> {
    fn pull<'call>(
        &'call self,
        _: &'call Scope,
        _: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        // When the answer is awaited, not when it is asked for: the client has the answer by
        // then, so nothing but the store and what runs before it can refuse it.
        Box::pin(std::future::poll_fn(|_| self.answered()))
    }

    fn push<'call>(
        &'call self,
        _: &'call Scope,
        _: (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer> {
        Box::pin(std::future::ready(Err(SyncError::Malformed)))
    }

    fn mark_batch<'call>(
        &'call self,
        _: &'call Scope,
        _: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer> {
        Box::pin(std::future::ready(Err(SyncError::Malformed)))
    }

    fn mark_one<'call>(
        &'call self,
        _: &'call Scope,
        _: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        Box::pin(std::future::ready(Err(SyncError::Malformed)))
    }
}

impl Meanwhile<'_> {
    fn answered(&self) -> Poll<Result<PullAnswer, SyncError>> {
        (self.then)();
        Poll::Ready(Ok(self.answer.clone()))
    }
}
