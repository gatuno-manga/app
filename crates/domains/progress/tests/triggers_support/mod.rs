//! The parts the tests of the triggers share.
//!
//! The real session, client and device are under the triggers, over the in-memory store, with a
//! counting stand-in for the server of a run. The clock is paused: a test sleeps to a moment and
//! looks at the requests made by then.

#![expect(
    clippy::missing_panics_doc,
    clippy::excessive_nesting,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_content::Content;
use gatuno_core::{ChapterId, ErrorCode, ServerAddress, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_http::{Config, Http, Reachability, TransportFailure};
use gatuno_progress::{
    AppSignals, BatchAnswer, ChapterProgress, ChapterRef, MarkOutcome, Outcome, Progress,
    PullAnswer, PulledRow, PushAnswer, RowState, Scope, Stamp, SyncError, SyncFuture, SyncServer,
    SyncSignals, Syncing,
};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::Migrations;
use gatuno_testkit::time::{Instant, sleep};
use gatuno_testkit::{FakeBiometricPrompt, FakeSecretStore, in_memory_store};
use serde_json::{Value, json};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use super::common::{ADA, book, chapter, image};

/// What the next request answers.
#[derive(Debug)]
pub enum Answer {
    /// It does what was asked.
    Fine,
    /// It fails.
    Fails(ErrorCode),
    /// "Too many requests", with this wait.
    Throttled(u64),
    /// It answers once the sender is used or dropped.
    Held(oneshot::Receiver<()>),
    /// It fails once the sender is used or dropped.
    Lost(oneshot::Receiver<()>),
    /// It refuses every row.
    Refuses,
    /// The run panics.
    Panics,
}

/// Whether the server refused the rows of a request that it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rows {
    Taken,
    Refused,
}

/// What the request of one mark carries in [`Request::pages`].
pub const MARK: u32 = u32::MAX;

/// One request of a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// When, in seconds since the start.
    pub second: u64,
    /// Whose.
    pub user: Scope,
    /// The page of each row sent; none for a pull.
    pub pages: Vec<u32>,
}

/// The counting stand-in.
#[derive(Debug)]
pub struct Counting {
    began: Instant,
    answers: Mutex<VecDeque<Answer>>,
    requests: Mutex<Vec<Request>>,
    /// Set for a server with no batch route: each mark is a request, with [`MARK`] as its page.
    pub no_batch: AtomicBool,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("lock")
}

fn stamp() -> Stamp {
    Stamp::parse("2026-02-03T04:05:06.000Z").expect("stamp")
}

fn accepted(row: &ChapterProgress) -> Outcome {
    Outcome::Accepted(PulledRow {
        book: row.book.clone(),
        chapter: row.chapter.clone(),
        page: row.page,
        total_pages: row.total_pages,
        completion: row.completion,
        state: RowState::Live,
        stamp: stamp(),
    })
}

fn nothing() -> PullAnswer {
    PullAnswer {
        rows: Vec::new(),
        cursor: None,
    }
}

impl Counting {
    async fn request(&self, scope: &Scope, pages: Vec<u32>) -> Result<Rows, SyncError> {
        let second = self.began.elapsed().as_secs();
        let user = scope.clone();
        locked(&self.requests).push(Request {
            second,
            user,
            pages,
        });
        let answer = locked(&self.answers).pop_front().unwrap_or(Answer::Fine);
        match answer {
            Answer::Fine => Ok(Rows::Taken),
            Answer::Fails(code) => Err(SyncError::Request(code)),
            Answer::Throttled(wait) => Err(SyncError::Throttled(Some(Duration::from_secs(wait)))),
            Answer::Held(released) => {
                released.await.ok();
                Ok(Rows::Taken)
            }
            Answer::Lost(released) => {
                released.await.ok();
                Err(SyncError::Request(ErrorCode::ServerError))
            }
            Answer::Refuses => Ok(Rows::Refused),
            Answer::Panics => panic!("the run of a test panics"),
        }
    }
}

impl SyncServer for Counting {
    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        _: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer> {
        Box::pin(async move {
            self.request(scope, Vec::new()).await?;
            Ok(nothing())
        })
    }

    fn push<'call>(
        &'call self,
        scope: &'call Scope,
        (_, rows): (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer> {
        Box::pin(async move {
            let pages = rows.iter().map(|row| row.page).collect();
            let taken = self.request(scope, pages).await?;
            let outcome = |row| match taken {
                Rows::Taken => accepted(row),
                Rows::Refused => Outcome::Refused,
            };
            Ok(PushAnswer {
                outcomes: rows.iter().map(outcome).collect(),
                pulled: nothing(),
            })
        })
    }

    fn mark_batch<'call>(
        &'call self,
        _: &'call Scope,
        chapters: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer> {
        let sent = chapters
            .iter()
            .map(|each| (each.clone(), MarkOutcome::Sent))
            .collect();
        let answer = if self.no_batch.load(Ordering::SeqCst) {
            BatchAnswer::NoRoute
        } else {
            BatchAnswer::Each(sent)
        };
        Box::pin(std::future::ready(Ok(answer)))
    }

    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        _: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome> {
        Box::pin(async move {
            self.request(scope, vec![MARK]).await?;
            Ok(MarkOutcome::Sent)
        })
    }
}

/// Who is signed in as the app starts.
#[derive(Debug, Clone, Copy)]
pub enum Who {
    /// Ada.
    Ada,
    /// Nobody.
    Guest,
}

/// The app of a test.
#[derive(Debug)]
pub struct App {
    /// The session.
    pub session: Arc<Session>,
    /// The client.
    pub http: Arc<Http>,
    /// The device.
    pub device: Arc<Device>,
    /// The object under test.
    pub progress: Progress,
    /// The stand-in.
    pub server: Arc<Counting>,
    address: ServerAddress,
    syncing: Option<Syncing>,
}

fn session_of(address: &ServerAddress, who: Who) -> Arc<Session> {
    let auth = match who {
        Who::Ada => TestAuth::SignedIn {
            user_id: UserId::new(ADA).expect("id"),
            roles: Vec::new(),
            expires_at: u64::MAX,
        },
        Who::Guest => TestAuth::SignedOut,
    };
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &auth);
    Arc::new(session.expect("session"))
}

fn device() -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Unmetered,
        can_authenticate: CanAuthenticate::Nothing,
    };
    Arc::new(Device::build(Arc::new(FakeBiometricPrompt::new()), start))
}

/// Lets the tasks that are ready run, without moving the clock.
pub async fn settle() {
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

impl App {
    /// An app that is built and whose triggers are not started.
    #[must_use]
    pub fn new(who: Who, server: Reachability) -> Self {
        let address = ServerAddress::new("https://gatuno.test").expect("address");
        let session = session_of(&address, who);
        let config = Config::new(Arc::clone(&session), Some(address.clone()), "device-1");
        // The probes of an unreachable client find no server.
        let http = Http::with_reachability(config, server, |_| {
            Box::pin(std::future::ready(Err(TransportFailure::Offline)))
        });
        let database =
            Arc::new(in_memory_store(&[Content::set(), Progress::set()]).expect("store"));
        Self {
            progress: Progress::build(database, Arc::clone(&session)),
            http: Arc::new(http),
            device: device(),
            server: Arc::new(Counting {
                began: Instant::now(),
                answers: Mutex::default(),
                requests: Mutex::default(),
                no_batch: AtomicBool::new(false),
            }),
            session,
            address,
            syncing: None,
        }
    }

    /// Starts the triggers, as the app does at its start, and lets the run of the start end.
    pub async fn start(&mut self) {
        let signals = AppSignals::new(&self.session, &self.http, &self.device);
        let server: Arc<dyn SyncServer> = Arc::<Counting>::clone(&self.server);
        let signals: Box<dyn SyncSignals> = Box::new(signals);
        let ports = (server, signals);
        self.syncing = Some(self.progress.start_sync(&Handle::current(), ports));
        settle().await;
    }

    /// A started app of Ada over a server that answers, with the run of the start forgotten.
    pub async fn running() -> Self {
        let mut app = Self::new(Who::Ada, Reachability::Reachable);
        app.start().await;
        app.forget();
        app
    }

    /// Drops the handle of the triggers.
    pub fn stop(&mut self) {
        self.syncing = None;
    }

    /// Sleeps until `second` and a moment after the start.
    pub async fn at(&self, second: u64) {
        let until = Duration::from_secs(second).saturating_add(Duration::from_millis(500));
        let left = until.saturating_sub(self.server.began.elapsed());
        sleep(left).await;
        settle().await;
    }

    /// The next requests answer so.
    pub fn next(&self, answers: impl IntoIterator<Item = Answer>) {
        locked(&self.server.answers).extend(answers);
    }

    /// The moments of the requests, in seconds.
    #[must_use]
    pub fn moments(&self) -> Vec<u64> {
        locked(&self.server.requests)
            .iter()
            .map(|each| each.second)
            .collect()
    }

    /// The requests made.
    #[must_use]
    pub fn requests(&self) -> Vec<Request> {
        locked(&self.server.requests).clone()
    }

    /// Forgets the requests made.
    pub fn forget(&self) {
        locked(&self.server.requests).clear();
    }

    /// The reader saves a page of chapter 1.
    pub async fn save(&self, page: u32) {
        let scope = self.progress.scope();
        let saved = self.progress.save(&scope, &image((1, 1000, page)));
        saved.expect("save");
        settle().await;
    }

    /// The reader marks chapter `number` read.
    ///
    /// # Panics
    /// When the store fails.
    pub async fn mark(&self, number: u32) {
        let scope = self.progress.scope();
        let chapter = ChapterRef {
            book: book(1),
            chapter: chapter(number),
        };
        self.progress.mark_read(&scope, &chapter).expect("mark");
        settle().await;
    }

    /// The reader was left.
    pub async fn send_now(&self) {
        self.progress.send_now();
        settle().await;
    }

    /// A chapter was opened.
    pub async fn opened(&self) {
        self.progress.opened();
        settle().await;
    }

    /// The app goes to the foreground or the background.
    pub async fn shown(&self, state: AppState) {
        self.device
            .set_lifecycle(state, ElapsedRealtime::from_millis(1));
        settle().await;
    }

    /// The server stops or starts answering.
    pub async fn reach(&self, value: Reachability) {
        self.http.set_reachability(value);
        settle().await;
    }

    /// The user signs out.
    pub async fn sign_out(&self) {
        drop(self.session.detach());
        settle().await;
    }

    /// `account` signs in.
    pub async fn sign_in(&self, account: &str) {
        let payload = json!({ "sub": account, "roles": [], "exp": u64::MAX });
        let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
        let header = part(&json!({ "alg": "none" }));
        let access = Token::new(format!("{header}.{}.sig", part(&payload)));
        let refresh = Token::new("refresh");
        let credentials = Credentials::new(self.address.origin().clone(), access, refresh);
        self.session.store_sign_in(credentials).expect("sign in");
        settle().await;
    }

    /// Whether the row of chapter 1 waits to be sent.
    #[must_use]
    pub fn waits(&self) -> bool {
        let scope = self.progress.scope();
        let rows = self.progress.unsynced_progress(scope.user()).expect("rows");
        rows.iter().any(|row| row.chapter == chapter(1))
    }
}
