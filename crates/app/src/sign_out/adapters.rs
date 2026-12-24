//! The ports over the real crates. Each is a thin call; the order and the bounds are in
//! `sequence.rs`.

use std::sync::Arc;

use gatuno_account::Account;
use gatuno_content::Content;
use gatuno_downloads::Engine;
use gatuno_http::{Http, endpoint};
use gatuno_progress::Progress;
use gatuno_realtime::Realtime;
use gatuno_session::{Credentials, Owner, SecretStore, SecretStoreError, Session};

use super::ports::{
    Boxed, Cancels, LogoutPort, PendingPort, Ports, RealtimePort, SessionPort, StepFailed, Stop,
    Taken, Wipes,
};
use crate::bootstrap::BootstrapFile;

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
                session: backing.session,
                secrets: backing.secrets,
            }),
            pending: Arc::new(FilePending(backing.file)),
            cancels,
            realtime: Arc::new(RealtimeHandle(backing.realtime)),
            profile: Arc::new(ProfileWipe(backing.account)),
            lists: Arc::new(ListsWipe(backing.content)),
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

/// `POST /auth/logout` with the detached tokens: the access token as the bearer and the refresh
/// token as the cookie the api reads it from. A caller-set `Authorization` is kept as it is and
/// starts no refresh. The tokens go only to the server that issued them.
async fn send_logout(http: &Http, credentials: Credentials) -> Result<(), StepFailed> {
    let issuer = http.base_url().map(|base| base.origin().clone());
    if issuer.as_ref() != Some(credentials.origin()) {
        return Err(StepFailed);
    }
    let bearer = format!("Bearer {}", credentials.access().expose());
    let cookie = format!("{REFRESH_COOKIE}{}", credentials.refresh().expose());
    let sent = http
        .post(endpoint::LOGOUT)
        .header("authorization", &bearer)
        .header("cookie", &cookie)
        .send()
        .await;
    sent.map(drop).map_err(|_| StepFailed)
}
