//! The ports over the real crates. Each is a thin call; the order and the bounds are in
//! `sequence.rs`.

use std::sync::Arc;

use gatuno_account::Account;
use gatuno_content::{Content, Covers};
use gatuno_downloads::Engine;
use gatuno_http::{Http, Response, endpoint};
use gatuno_progress::Progress;
use gatuno_realtime::Realtime;
use gatuno_session::{Credentials, Owner, RefreshOutcome, SecretStore, SecretStoreError, Session};
use serde_json::Value;

use super::ports::{
    Boxed, Cancels, LogoutPort, MarkerPort, PendingPort, Ports, RealtimePort, SessionPort,
    StepFailed, Stop, Taken, Wipes,
};
use crate::bootstrap::BootstrapFile;
use crate::config::BootstrapDir;

/// The file whose presence says a wipe of the stored data did not finish.
const MARKER: &str = "wipe_pending";

/// The cookie the api reads the refresh token from.
const REFRESH_COOKIE: &str = "refreshToken=";

/// The objects the real ports call.
#[derive(Debug, Clone)]
pub struct Backing {
    /// The session.
    pub session: Arc<Session>,
    /// The secret store the session persists to.
    pub secrets: Arc<dyn SecretStore>,
    /// The bootstrap file.
    pub file: BootstrapFile,
    /// The client the logout call goes through.
    pub http: Arc<Http>,
    /// The realtime connection.
    pub realtime: Arc<Realtime>,
    /// The account domain, whose cached profile is removed.
    pub account: Arc<Account>,
    /// The content domain, whose cached lists are removed.
    pub content: Arc<Content>,
    /// The covers of the cached books, whose unreferenced books are removed.
    pub covers: Arc<Covers>,
    /// The directory of the bootstrap file, where the wipe-pending marker lives.
    pub bootstrap_dir: BootstrapDir,
    /// The progress domain, whose operations are cancelled.
    pub progress: Arc<Progress>,
    /// The download engine, when the build has one.
    pub engine: Option<Arc<Engine>>,
}

impl Ports {
    /// The ports over the real crates.
    #[must_use]
    pub fn over(backing: Backing) -> Self {
        let mut cancels: Vec<Arc<dyn Cancels>> = vec![Arc::new(ProgressCancels(backing.progress))];
        cancels.extend(backing.engine.map(engine_cancels));
        Self {
            session: Arc::new(SessionHandle {
                session: Arc::clone(&backing.session),
                secrets: backing.secrets,
            }),
            pending: Arc::new(FilePending(backing.file)),
            cancels,
            realtime: Arc::new(RealtimeHandle(backing.realtime)),
            profile: Arc::new(ProfileWipe(backing.account)),
            lists: Arc::new(ListsWipe(backing.content)),
            books: Arc::new(BooksWipe {
                covers: backing.covers,
                session: Arc::clone(&backing.session),
            }),
            wipe_marker: Arc::new(FileMarker(backing.bootstrap_dir.as_path().join(MARKER))),
            logout: Arc::new(HttpLogout(backing.http)),
        }
    }
}

#[derive(Debug)]
struct SessionHandle {
    session: Arc<Session>,
    secrets: Arc<dyn SecretStore>,
}

impl SessionPort for SessionHandle {
    fn detach(&self) -> Taken {
        let detached = self.session.detach();
        Taken {
            credentials: detached.credentials().cloned(),
            cleared: detached.cleared().map_err(|error| match error {
                gatuno_session::SessionError::Store(cause) => cause,
                gatuno_session::SessionError::Encoding => SecretStoreError::Transient,
            }),
        }
    }

    fn clear_again(&self) -> Result<(), SecretStoreError> {
        self.secrets.clear_owner(Owner::Session)
    }

    fn saved_sign_ins(&self) -> u64 {
        self.session.saved_sign_ins().current()
    }
}

#[derive(Debug)]
struct FilePending(BootstrapFile);

impl PendingPort for FilePending {
    fn set(&self) -> Result<(), StepFailed> {
        self.0.set_clear_session_pending().map_err(|_| StepFailed)
    }

    fn reset(&self) -> Result<(), StepFailed> {
        self.0.reset_clear_session_pending().map_err(|_| StepFailed)
    }
}

#[derive(Debug)]
struct ProgressCancels(Arc<Progress>);

impl Cancels for ProgressCancels {
    fn capture(&self) -> Stop {
        let (progress, scope) = (Arc::clone(&self.0), self.0.scope());
        stop_with(move || progress.cancel(&scope))
    }
}

fn engine_cancels(engine: Arc<Engine>) -> Arc<dyn Cancels> {
    Arc::new(EngineCancels(engine))
}

#[derive(Debug)]
struct EngineCancels(Arc<Engine>);

impl Cancels for EngineCancels {
    fn capture(&self) -> Stop {
        let (engine, scope) = (Arc::clone(&self.0), self.0.scope());
        stop_with(move || engine.cancel(&scope))
    }
}

/// A [`Stop`] that runs `cancel`, a call that returns at once.
fn stop_with(cancel: impl FnOnce() + Send + 'static) -> Stop {
    Box::new(move || {
        cancel();
        done()
    })
}

/// A call that has already finished.
fn done() -> Boxed<'static, ()> {
    Box::pin(std::future::ready(()))
}

#[derive(Debug)]
struct RealtimeHandle(Arc<Realtime>);

impl RealtimePort for RealtimeHandle {
    fn disconnect(&self) -> Boxed<'_, ()> {
        self.0.disconnect();
        done()
    }
}

#[derive(Debug)]
struct ProfileWipe(Arc<Account>);

impl Wipes for ProfileWipe {
    fn name(&self) -> &'static str {
        "profile"
    }

    fn wipe(&self) -> Boxed<'_, Result<(), StepFailed>> {
        let account = Arc::clone(&self.0);
        Box::pin(blocking(move || account.clear().map_err(|_| StepFailed)))
    }
}

#[derive(Debug)]
struct ListsWipe(Arc<Content>);

impl Wipes for ListsWipe {
    fn name(&self) -> &'static str {
        "lists"
    }

    fn wipe(&self) -> Boxed<'_, Result<(), StepFailed>> {
        let content = Arc::clone(&self.0);
        Box::pin(blocking(move || clear_lists(&content)))
    }
}

#[derive(Debug)]
struct BooksWipe {
    covers: Arc<Covers>,
    session: Arc<Session>,
}

impl Wipes for BooksWipe {
    fn name(&self) -> &'static str {
        "books"
    }

    fn wipe(&self) -> Boxed<'_, Result<(), StepFailed>> {
        let (covers, session) = (Arc::clone(&self.covers), Arc::clone(&self.session));
        Box::pin(blocking(move || clear_books(&covers, &session)))
    }
}

/// Spares the user of the session now: the guest after a sign-out, or whoever signed in since.
fn clear_books(covers: &Covers, session: &Session) -> Result<(), StepFailed> {
    let now = session.auth_state().current();
    covers
        .clear_unreferenced(now.user_id())
        .map(drop)
        .map_err(|_| StepFailed)
}

#[derive(Debug)]
struct FileMarker(std::path::PathBuf);

impl MarkerPort for FileMarker {
    fn is_set(&self) -> bool {
        self.0.exists()
    }

    fn set(&self) -> Result<(), StepFailed> {
        std::fs::write(&self.0, b"1").map_err(|_| StepFailed)
    }

    fn clear(&self) -> Result<(), StepFailed> {
        let removed = std::fs::remove_file(&self.0);
        removed.or_else(ignore_missing).map_err(|_| StepFailed)
    }
}

fn ignore_missing(error: std::io::Error) -> std::io::Result<()> {
    match error.kind() {
        std::io::ErrorKind::NotFound => Ok(()),
        _ => Err(error),
    }
}

fn clear_lists(content: &Content) -> Result<(), StepFailed> {
    content.clear_lists().map_err(|_| StepFailed)
}

/// Runs a store call off the runtime threads, so a slow one holds up nothing but its own bound.
async fn blocking(
    work: impl FnOnce() -> Result<(), StepFailed> + Send + 'static,
) -> Result<(), StepFailed> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| StepFailed)?
}

#[derive(Debug)]
struct HttpLogout(Arc<Http>);

impl LogoutPort for HttpLogout {
    fn logout(&self, credentials: Credentials) -> Boxed<'_, Result<(), StepFailed>> {
        Box::pin(send_logout(&self.0, credentials))
    }
}

/// Ends the session of the detached tokens, which go only to the server that issued them.
///
/// The api asks for a valid access token as well as the refresh token, and an access token lives
/// for minutes (gatuno-manga/api#168). When it has expired, the refresh token gets a new pair and
/// the logout is sent with that; the new pair is stored nowhere.
async fn send_logout(http: &Http, held: Credentials) -> Result<(), StepFailed> {
    let issuer = http.base_url().map(|base| base.origin().clone());
    if issuer.as_ref() != Some(held.origin()) {
        return Err(StepFailed);
    }
    let first = ask_logout(http, &held).await?;
    if !is_expired_access(&first) {
        return ended(&first);
    }
    let renewed = renew(http, &held).await?;
    ended(&ask_logout(http, &renewed).await?)
}

/// `GET /auth/logout`, the only method the api has for it, with the access token as the bearer and
/// the refresh token as the cookie the api reads it from. A caller-set `Authorization` is kept as
/// it is and starts no refresh of the client.
async fn ask_logout(http: &Http, held: &Credentials) -> Result<Response, StepFailed> {
    let bearer = format!("Bearer {}", held.access().expose());
    let cookie = format!("{REFRESH_COOKIE}{}", held.refresh().expose());
    http.get(endpoint::LOGOUT)
        .header("authorization", &bearer)
        .header("cookie", &cookie)
        .any_status()
        .send()
        .await
        .map_err(|_| StepFailed)
}

fn ended(reply: &Response) -> Result<(), StepFailed> {
    let done = reply.status().is_success();
    done.then_some(()).ok_or(StepFailed)
}

/// A 401 about the access token. One about the refresh token has a `code`: the session is over on
/// the server, and a refresh would be refused too.
fn is_expired_access(reply: &Response) -> bool {
    let said: Value = serde_json::from_slice(reply.body()).unwrap_or_default();
    reply.status().as_u16() == 401 && said.get("code").is_none()
}

async fn renew(http: &Http, held: &Credentials) -> Result<Credentials, StepFailed> {
    let port = http.refresh_port();
    match port.refresh(held.origin(), held.refresh()).await {
        RefreshOutcome::Renewed(new) => Ok(Credentials::new(
            held.origin().clone(),
            new.access,
            new.refresh,
        )),
        RefreshOutcome::Refused | RefreshOutcome::Untrusted | RefreshOutcome::Transient => {
            Err(StepFailed)
        }
    }
}
