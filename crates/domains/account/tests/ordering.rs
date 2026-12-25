//! Which of two answers for the profile wins, by when their requests started: fetches and
//! uploads whose answers come in another order than their requests (#813). It runs over the real
//! client, session and store, on a transport that answers when the test says so and on the
//! paused clock, so a pause ends only when every task waits.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::future::Future;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_account::{Account, ImageKind, Loaded, Origin, Profile, RefreshError, Wiring};
use gatuno_core::ServerAddress;
use gatuno_http::{
    Config, Http, Reachability, Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{Session, TestAuth};
use gatuno_store::Database;
use gatuno_testkit::{FakeSecretStore, block_on_paused, time};
use http::{HeaderMap, StatusCode};
use serde_json::json;
use tempfile::TempDir;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use common::{
    ANA, ANA_TOKEN, AVATAR, BRUNO, BRUNO_TOKEN, PROFILE, ana_json_with_avatar, ana_with_avatar,
    rows, sign_in, store,
};

const SERVER: &str = "https://gatuno.example";
const PICKED: &str = "avatar.png";
const OLD: &str = "https://cdn.example/old.png";
const NEW: &str = "https://cdn.example/new.png";
const LATER: &str = "https://cdn.example/later.png";

fn user_of(token: &str) -> &'static str {
    if token == ANA_TOKEN { ANA } else { BRUNO }
}

/// One step of a test. A request is named by its place among the profile requests the server
/// got; the fetch of the sign-in at the start is number 0.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// A refresh starts, and its request reaches the server.
    Fetch,
    /// An avatar upload starts, and its request reaches the server.
    Upload,
    /// The server answers this request with the profile of its user and this avatar.
    Answer(usize, &'static str),
    /// The server answers this request with this status.
    Refuse(usize, StatusCode),
    /// The connection of this request fails: the server cannot be reached.
    Lose(usize),
    /// The user signs out, and the user of this token signs in, whose fetch then starts.
    SignInAs(&'static str),
    /// The user signs out.
    SignOut,
    /// From now on the store takes no profile row.
    BreakStore,
}

/// A profile request that waits for its answer.
struct Asked {
    user: &'static str,
    reply: oneshot::Sender<Reply>,
}

type Asking = mpsc::UnboundedSender<oneshot::Sender<Reply>>;

/// Passes each profile request to the test, and answers the health probe itself.
fn transport(asked: Asking) -> impl Fn(SentRequest) -> ReplyFuture {
    move |sent| match sent.url.path() {
        PROFILE | AVATAR => Box::pin(asking(&asked)),
        _ => Box::pin(std::future::ready(Ok(answer(
            StatusCode::OK,
            String::new(),
        )))),
    }
}

/// The answer the test gives. A test that ends without one drops the request.
fn asking(asked: &Asking) -> impl Future<Output = Reply> + use<> {
    let (reply, answered) = oneshot::channel();
    asked.send(reply).expect("the test listens");
    async { answered.await.unwrap_or(Err(TransportFailure::Transient)) }
}

fn answer(status: StatusCode, body: String) -> WireResponse {
    WireResponse {
        status,
        headers: HeaderMap::new(),
        body: Bytes::from(body),
    }
}

fn profile_of(user: &str, avatar: &str) -> WireResponse {
    let mut body = ana_json_with_avatar(avatar);
    body["data"]["id"] = json!(user);
    answer(StatusCode::OK, body.to_string())
}

struct Rig {
    account: Arc<Account>,
    session: Arc<Session>,
    database: Arc<Database>,
    arriving: mpsc::UnboundedReceiver<oneshot::Sender<Reply>>,
    asked: Vec<Option<Asked>>,
    user: &'static str,
    fetches: Vec<JoinHandle<Result<Loaded, RefreshError>>>,
    /// Holds the file to upload, [`PICKED`].
    directory: TempDir,
}

/// The session of Ana and the client over it, whose requests arrive at the test.
fn client() -> (
    Arc<Session>,
    Http,
    mpsc::UnboundedReceiver<oneshot::Sender<Reply>>,
) {
    let address = ServerAddress::new(SERVER).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let origin = address.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    sign_in(&session, SERVER, ANA_TOKEN);
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let (told, arriving) = mpsc::unbounded_channel();
    let http = Http::with_reachability(config, Reachability::Reachable, transport(told));
    (session, http, arriving)
}

fn rig() -> Rig {
    let (session, http, arriving) = client();
    let database = store();
    let wiring = Wiring {
        database: Arc::clone(&database),
        session: Arc::clone(&session),
        http: Arc::new(http),
    };
    let directory = TempDir::new().expect("directory");
    std::fs::write(directory.path().join(PICKED), b"\x89PNG\r\n\x1a\npixels").expect("written");
    Rig {
        account: Arc::new(Account::build(wiring, &Handle::current())),
        session,
        database,
        arriving,
        asked: Vec::new(),
        user: ANA,
        fetches: Vec::new(),
        directory,
    }
}

async fn refresh_of(account: Arc<Account>) -> Result<Loaded, RefreshError> {
    account.refresh().await
}

async fn upload_of(account: Arc<Account>, file: PathBuf) -> Option<Profile> {
    account.upload(ImageKind::Avatar, &file).await.ok()
}

impl Rig {
    /// Lets every task run until it waits for the test, and takes the requests that came.
    async fn settle(&mut self) {
        time::sleep(Duration::from_millis(1)).await;
        let user = self.user;
        let arrived = std::iter::from_fn(|| self.arriving.try_recv().ok());
        let arrived = arrived.map(|reply| Some(Asked { user, reply }));
        self.asked.extend(arrived);
    }

    /// Answers a request. One whose task was stopped takes no answer.
    fn reply(&mut self, request: usize, reply: Reply) {
        let asked = self.asked[request].take().expect("one answer each");
        asked.reply.send(reply).ok();
    }

    fn answer(&mut self, request: usize, avatar: &str) {
        let asked = self.asked[request].as_ref().expect("one answer each");
        let profile = profile_of(asked.user, avatar);
        self.reply(request, Ok(profile));
    }

    fn refuse(&mut self, request: usize, status: StatusCode) {
        self.reply(request, Ok(answer(status, String::new())));
    }

    fn sign_out(&self) {
        drop(self.session.detach());
    }

    fn sign_in_as(&mut self, token: &str) {
        self.sign_out();
        self.user = user_of(token);
        sign_in(&self.session, SERVER, token);
    }

    fn start_fetch(&mut self) {
        let fetch = tokio::spawn(refresh_of(Arc::clone(&self.account)));
        self.fetches.push(fetch);
    }

    fn start_upload(&self) {
        let picked = self.directory.path().join(PICKED);
        drop(tokio::spawn(upload_of(Arc::clone(&self.account), picked)));
    }

    fn break_store(&self) {
        let refuse = "CREATE TRIGGER full BEFORE INSERT ON account_profile \
             BEGIN SELECT RAISE(ABORT, 'full'); END";
        let connection = self.database.connection();
        connection.execute_batch(refuse).expect("trigger");
    }

    fn take(&mut self, step: Step) {
        match step {
            Step::Fetch => self.start_fetch(),
            Step::Upload => self.start_upload(),
            Step::Answer(request, avatar) => self.answer(request, avatar),
            Step::Refuse(request, status) => self.refuse(request, status),
            Step::Lose(request) => self.reply(request, Err(TransportFailure::Offline)),
            Step::SignInAs(token) => self.sign_in_as(token),
            Step::SignOut => self.sign_out(),
            Step::BreakStore => self.break_store(),
        }
    }

    fn shown(&self) -> Option<String> {
        let state = self.account.profile().current();
        state.profile().and_then(|known| known.avatar_url.clone())
    }

    /// The avatar that shows and the one of the cached row.
    fn avatars(&self) -> (Option<String>, Option<String>) {
        let row = rows(&self.database).pop();
        (self.shown(), row.and_then(|(_, avatar)| avatar))
    }
}

/// The rig after `steps`, each taken once everything the one before it set off has ended.
async fn after(steps: &[Step]) -> Rig {
    let mut rig = rig();
    rig.settle().await;
    for step in steps {
        rig.take(*step);
        rig.settle().await;
    }
    rig
}

async fn avatars_after(steps: &[Step]) -> (Option<String>, Option<String>) {
    after(steps).await.avatars()
}

fn seen(steps: &[Step]) -> (Option<String>, Option<String>) {
    block_on_paused(avatars_after(steps)).expect("runtime")
}

/// This avatar shows and is in the cached row.
fn both(avatar: &str) -> (Option<String>, Option<String>) {
    (Some(avatar.to_owned()), Some(avatar.to_owned()))
}

#[test]
fn the_fetch_of_the_sign_in_that_ends_after_a_later_upload_does_not_undo_it() {
    let steps = [Step::Upload, Step::Answer(1, NEW), Step::Answer(0, OLD)];
    assert_eq!(seen(&steps), both(NEW));
}

#[test]
fn two_fetches_that_started_before_an_upload_do_not_undo_it_in_any_order() {
    for [first, second] in [[1, 2], [2, 1]] {
        let steps = [
            Step::Answer(0, OLD),
            Step::Fetch,
            Step::Fetch,
            Step::Upload,
            Step::Answer(3, NEW),
            Step::Answer(first, OLD),
            Step::Answer(second, OLD),
        ];
        assert_eq!(seen(&steps), both(NEW));
    }
}

/// The server may have read the profile for a fetch before it took the upload, whichever
/// request came first: a fetch that overlaps the upload never replaces its answer.
#[test]
fn a_fetch_that_started_while_an_upload_ran_does_not_undo_it_in_any_order() {
    for [first, second] in [[(1, NEW), (2, OLD)], [(2, OLD), (1, NEW)]] {
        let steps = [
            Step::Answer(0, OLD),
            Step::Upload,
            Step::Fetch,
            Step::Answer(first.0, first.1),
            Step::Answer(second.0, second.1),
        ];
        assert_eq!(seen(&steps), both(NEW));
    }
}

#[test]
fn a_fetch_that_started_after_an_upload_replaces_its_answer() {
    let steps = [
        Step::Upload,
        Step::Answer(1, NEW),
        Step::Fetch,
        Step::Answer(2, LATER),
        Step::Answer(0, OLD),
    ];
    assert_eq!(seen(&steps), both(LATER));
}

#[test]
fn of_two_fetches_the_one_that_started_later_wins_in_any_order() {
    let ended_first = [Step::Fetch, Step::Answer(1, NEW), Step::Answer(0, OLD)];
    let ended_last = [Step::Fetch, Step::Answer(0, OLD), Step::Answer(1, NEW)];
    assert_eq!(seen(&ended_first), both(NEW));
    assert_eq!(seen(&ended_last), both(NEW));
}

#[test]
fn an_upload_that_failed_does_not_stop_a_fetch_that_started_before_or_after_it() {
    for failure in [
        Step::Refuse(1, StatusCode::INTERNAL_SERVER_ERROR),
        Step::Lose(1),
    ] {
        let before = [Step::Upload, failure, Step::Answer(0, LATER)];
        assert_eq!(seen(&before), both(LATER));
        let later = [Step::Upload, failure, Step::Fetch, Step::Answer(2, LATER)];
        assert_eq!(seen(&later), both(LATER));
    }
}

#[test]
fn a_fetch_that_failed_does_not_stop_an_older_one() {
    let steps = [
        Step::Fetch,
        Step::Refuse(1, StatusCode::INTERNAL_SERVER_ERROR),
        Step::Answer(0, LATER),
    ];
    assert_eq!(seen(&steps), both(LATER));
}

/// The answer of the late fetch is what shows, not the image the upload replaced.
#[test]
fn a_fetch_that_an_upload_overtook_answers_the_profile_of_the_upload() {
    let steps = [
        Step::Fetch,
        Step::Upload,
        Step::Answer(2, NEW),
        Step::Answer(1, OLD),
    ];
    let answered = block_on_paused(async {
        let mut rig = after(&steps).await;
        rig.fetches.remove(0).await.expect("joined")
    });
    let newest = Loaded {
        profile: ana_with_avatar(NEW),
        origin: Origin::Server,
    };
    assert_eq!(answered.expect("runtime"), Ok(newest));
}

/// Offline a fetch answers the cached row, which is no newer than what shows.
#[test]
fn a_fetch_answered_from_the_cache_does_not_stop_an_older_one_the_server_answers() {
    let steps = [
        Step::Answer(0, OLD),
        Step::Fetch,
        Step::Fetch,
        Step::Lose(2),
        Step::Answer(1, NEW),
    ];
    assert_eq!(seen(&steps), both(NEW));
}

#[test]
fn an_upload_the_store_did_not_take_is_not_undone_by_the_older_row() {
    let steps = [
        Step::Answer(0, OLD),
        Step::BreakStore,
        Step::Upload,
        Step::Answer(1, NEW),
        Step::Fetch,
        Step::Lose(2),
    ];
    assert_eq!(seen(&steps), (Some(NEW.to_owned()), Some(OLD.to_owned())));
}

/// The upload of the session before neither shows nor outranks the fetch of the new one.
#[test]
fn an_upload_of_an_older_session_is_dropped_and_does_not_stop_the_fetch_of_the_new_one() {
    for token in [ANA_TOKEN, BRUNO_TOKEN] {
        let late = [
            Step::Answer(0, OLD),
            Step::Upload,
            Step::SignInAs(token),
            Step::Answer(1, NEW),
            Step::Answer(2, LATER),
        ];
        assert_eq!(seen(&late), both(LATER));
        let ended = [
            Step::Upload,
            Step::Answer(1, NEW),
            Step::SignInAs(token),
            Step::Answer(2, LATER),
            Step::Answer(0, OLD),
        ];
        assert_eq!(seen(&ended), both(LATER));
    }
}

#[test]
fn nothing_shows_or_is_cached_when_the_user_signed_out_before_the_answers_came() {
    let steps = [
        Step::Answer(0, OLD),
        Step::Fetch,
        Step::Upload,
        Step::SignOut,
        Step::Answer(2, NEW),
        Step::Answer(1, OLD),
    ];
    assert_eq!(seen(&steps), (None, None));
}
